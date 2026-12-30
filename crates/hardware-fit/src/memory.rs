use anyhow::Result;
#[cfg(any(test, all(target_os = "macos", target_arch = "aarch64")))]
use anyhow::{ensure, Context};

/// Estimate available bytes after refreshing system memory, without counting the compressor twice.
#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
pub fn available_memory(system: &sysinfo::System) -> Result<u64> {
    Ok(system.available_memory())
}

#[cfg(any(test, all(target_os = "macos", target_arch = "aarch64")))]
fn available_bytes(
    physical: u64,
    page: u64,
    free: u32,
    inactive: u32,
    speculative: u32,
    file_backed: u32,
) -> Result<u64> {
    ensure!(
        page.is_power_of_two() && physical > 0 && physical.is_multiple_of(page),
        "Invalid Mach page size or physical memory"
    );
    let pages = physical / page;
    ensure!(
        u64::from(free) + u64::from(inactive) <= pages && u64::from(file_backed) <= pages,
        "Mach page counters exceed physical memory"
    );
    // XNU includes speculative pages in free_count. The compressor is outside these queues.
    let idle = free
        .checked_sub(speculative)
        .context("Invalid Mach speculative count")?;
    let cache = (u64::from(inactive) + u64::from(speculative)).min(u64::from(file_backed));
    Ok((u64::from(idle) + cache) * page)
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub fn available_memory(system: &sysinfo::System) -> Result<u64> {
    use mach2::{
        mach_init::mach_host_self, mach_port::mach_port_deallocate, traps::mach_task_self,
    };
    use std::mem::{offset_of, size_of};

    let mut count = libc::HOST_VM_INFO64_COUNT;
    // SAFETY: vm_statistics64 contains only integer counters and count is the buffer size in words.
    let mut stats: libc::vm_statistics64 = unsafe { std::mem::zeroed() };
    let (page, status, released) = unsafe {
        let page = libc::sysconf(libc::_SC_PAGESIZE);
        let port = mach_host_self();
        let status = libc::host_statistics64(
            port,
            libc::HOST_VM_INFO64,
            (&raw mut stats).cast(),
            &mut count,
        );
        (page, status, mach_port_deallocate(mach_task_self(), port))
    };
    ensure!(
        released == libc::KERN_SUCCESS,
        "Cannot release Mach host port ({released})"
    );
    ensure!(
        status == libc::KERN_SUCCESS,
        "HOST_VM_INFO64 failed ({status})"
    );
    // Older kernels may omit trailing counters added by newer SDKs.
    let required =
        offset_of!(libc::vm_statistics64, internal_page_count) / size_of::<libc::integer_t>();
    ensure!(
        count <= libc::HOST_VM_INFO64_COUNT && count as usize >= required,
        "Invalid HOST_VM_INFO64 length ({count})"
    );
    available_bytes(
        system.total_memory(),
        page.try_into().context("Cannot read Mach page size")?,
        stats.free_count,
        stats.inactive_count,
        stats.speculative_count,
        stats.external_page_count,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mach_counts_speculative_pages_once_and_bounds_reclaimable_cache() {
        for page in [4096, 16384] {
            let ram = 100 * page;
            assert_eq!(
                available_bytes(ram, page, 30, 40, 10, 80).unwrap(),
                70 * page
            );
            assert_eq!(
                available_bytes(ram, page, 30, 40, 10, 25).unwrap(),
                45 * page
            );
            assert_eq!(
                available_bytes(ram, page, 30, 40, 10, 0).unwrap(),
                20 * page
            );
            assert_eq!(available_bytes(ram, page, 0, 0, 0, 0).unwrap(), 0);
        }
    }

    #[test]
    fn invalid_mach_counters_cannot_admit_a_model() {
        let ram = 24 << 30;
        for page in [0, 4095, 1 << 35] {
            assert!(available_bytes(ram, page, 0, 0, 0, 0).is_err());
        }
        assert!(available_bytes(ram, 16384, 1, 0, 2, 2).is_err());
        assert!(available_bytes(ram, 16384, u32::MAX, 1, 0, 0).is_err());
        assert!(available_bytes(ram, 16384, 0, 0, 0, u32::MAX).is_err());
    }
}
