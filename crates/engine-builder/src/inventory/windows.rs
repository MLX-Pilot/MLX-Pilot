use super::{Cuda, MIB};
use std::{
    ffi::{c_char, c_void, CStr},
    sync::OnceLock,
};
use windows::{
    core::{s, w, Interface},
    Win32::{
        Graphics::Dxgi::{
            CreateDXGIFactory1, IDXGIAdapter3, IDXGIFactory1, DXGI_ADAPTER_DESC1,
            DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO,
        },
        System::{
            LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
            ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION},
        },
    },
};

pub(super) fn commit_free_mib() -> Option<u64> {
    let mut perf = PERFORMANCE_INFORMATION::default();
    // SAFETY: the buffer and its length describe the Win32 structure exactly.
    unsafe { GetPerformanceInfo(&mut perf, size_of::<PERFORMANCE_INFORMATION>() as u32).ok()? };
    let pages = perf.CommitLimit.saturating_sub(perf.CommitTotal);
    Some(pages.checked_mul(perf.PageSize)? as u64 / MIB)
}

fn dxgi_available_mib() -> Option<u64> {
    let mut budget: Option<u64> = None;
    // SAFETY: the COM wrappers own each queried interface, and each output is a local struct.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        for index in 0..32 {
            let Ok(adapter) = factory.EnumAdapters1(index) else {
                break;
            };
            let mut desc = DXGI_ADAPTER_DESC1::default();
            adapter.GetDesc1(&mut desc).ok()?;
            if desc.VendorId != 0x10DE {
                continue;
            }
            let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            adapter
                .cast::<IDXGIAdapter3>()
                .ok()?
                .QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info)
                .ok()?;
            // WDDM can expose several display adapters for the single physical GPU verified by NVML.
            let free = info.Budget.saturating_sub(info.CurrentUsage) / MIB;
            budget = Some(budget.map_or(free, |current| current.min(free)));
        }
    }
    budget
}

#[repr(C)]
#[derive(Default)]
struct Memory {
    total: u64,
    free: u64,
    used: u64,
}

type Device = *mut c_void;
type Pcie = unsafe extern "C" fn(Device, *mut u32) -> i32;
struct Nvml {
    count: unsafe extern "C" fn(*mut u32) -> i32,
    handle: unsafe extern "C" fn(u32, *mut Device) -> i32,
    version: unsafe extern "C" fn(*mut c_char, u32) -> i32,
    uuid: unsafe extern "C" fn(Device, *mut c_char, u32) -> i32,
    generation: Pcie,
    width: Pcie,
    memory: unsafe extern "C" fn(Device, *mut Memory) -> i32,
}

// A single process-lifetime NVML session avoids spawning nvidia-smi for every telemetry sample.
fn nvml() -> Option<&'static Nvml> {
    static API: OnceLock<Option<Nvml>> = OnceLock::new();
    API.get_or_init(|| {
        // SAFETY: only the system copy is loaded. Each type matches its named symbol in nvml.h.
        unsafe {
            let module = LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            macro_rules! symbol {
                ($name:literal, $ty:ty) => {
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(
                        GetProcAddress(module, s!($name))?,
                    )
                };
            }
            let api = Nvml {
                count: symbol!(
                    "nvmlDeviceGetCount_v2",
                    unsafe extern "C" fn(*mut u32) -> i32
                ),
                handle: symbol!(
                    "nvmlDeviceGetHandleByIndex_v2",
                    unsafe extern "C" fn(u32, *mut Device) -> i32
                ),
                version: symbol!(
                    "nvmlSystemGetDriverVersion",
                    unsafe extern "C" fn(*mut c_char, u32) -> i32
                ),
                uuid: symbol!(
                    "nvmlDeviceGetUUID",
                    unsafe extern "C" fn(Device, *mut c_char, u32) -> i32
                ),
                generation: symbol!("nvmlDeviceGetCurrPcieLinkGeneration", Pcie),
                width: symbol!("nvmlDeviceGetCurrPcieLinkWidth", Pcie),
                memory: symbol!(
                    "nvmlDeviceGetMemoryInfo",
                    unsafe extern "C" fn(Device, *mut Memory) -> i32
                ),
            };
            let init = symbol!("nvmlInit_v2", unsafe extern "C" fn() -> i32);
            (init() == 0).then_some(api)
        }
    })
    .as_ref()
}

impl Nvml {
    fn device(&self) -> Option<(Device, Memory)> {
        let mut count = 0;
        let mut device = std::ptr::null_mut();
        let mut mem = Memory::default();
        // SAFETY: use the opaque handle only after NVML has confirmed a single live device.
        unsafe {
            if (self.count)(&mut count) != 0
                || count != 1
                || (self.handle)(0, &mut device) != 0
                || device.is_null()
                || (self.memory)(device, &mut mem) != 0
            {
                return None;
            }
        }
        Some((device, mem))
    }
}

pub(super) fn used_mib() -> Option<u64> {
    Some(nvml()?.device()?.1.used / MIB)
}

pub(super) fn cuda() -> Option<Cuda> {
    let api = nvml()?;
    let (device, memory) = api.device()?;
    let mut uuid = [0u8; 96];
    let mut driver = [0u8; 96];
    let mut generation = 0;
    let mut width = 0;
    // SAFETY: device came from this NVML session and local output buffers match passed capacities.
    let (pcie_gen, pcie_width) = unsafe {
        if (api.uuid)(device, uuid.as_mut_ptr().cast(), uuid.len() as u32) != 0
            || (api.version)(driver.as_mut_ptr().cast(), driver.len() as u32) != 0
        {
            return None;
        }
        (
            ((api.generation)(device, &mut generation) == 0).then_some(generation),
            ((api.width)(device, &mut width) == 0).then_some(width),
        )
    };
    let string = |raw: &[u8]| {
        CStr::from_bytes_until_nul(raw)
            .ok()?
            .to_str()
            .ok()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    Some(Cuda {
        uuid: string(&uuid)?,
        driver: string(&driver)?,
        free_mib: memory.free / MIB,
        dxgi_mib: dxgi_available_mib(),
        pcie_gen,
        pcie_width,
    })
}
