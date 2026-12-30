//! Shared Apple Silicon probe. Each backend budgets its own allocations.
use anyhow::Result;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
use anyhow::{ensure, Context};

#[derive(Clone, Copy)]
pub(crate) struct Host {
    pub(crate) physical: u64,
    pub(crate) available: u64,
    pub(crate) working_set: u64,
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub(crate) fn host() -> Result<Option<Host>> {
    use objc2_metal::{MTLCreateSystemDefaultDevice, MTLDevice};
    // Required by MTLCreateSystemDefaultDevice in headless executables.
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {}
    let gpu = MTLCreateSystemDefaultDevice().context("No Metal device")?;
    ensure!(gpu.hasUnifiedMemory(), "Expected unified memory");
    let mut system = sysinfo::System::new();
    system.refresh_memory();
    Ok(Some(Host {
        physical: system.total_memory(),
        available: mlx_hardware_fit::available_memory(&system)?,
        working_set: gpu.recommendedMaxWorkingSetSize(),
    }))
}

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
pub(crate) fn host() -> Result<Option<Host>> {
    Ok(None)
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn real_metal_host_reports_bounded_memory() {
    let h = host().unwrap().unwrap();
    let mut system = sysinfo::System::new();
    system.refresh_memory();
    assert!(h.working_set > 0 && h.available <= h.physical);
    eprintln!(
        "physical_bytes={} mach_available_bytes={} sysinfo_available_bytes={} working_set_bytes={}",
        h.physical,
        h.available,
        system.available_memory(),
        h.working_set
    );
}
