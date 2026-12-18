use crate::ProviderError;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use tokio::process::Child;
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};

/// Keep the returned handle with the spawned child. Process exit can bypass Rust destructors.
pub fn attach_kill_on_close_job(child: &Child) -> Result<OwnedHandle, ProviderError> {
    let process = child
        .raw_handle()
        .ok_or_else(|| ProviderError::Unavailable {
            details: "processo filho nao expos handle no Windows".to_string(),
        })?;
    let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    if handle.is_null() {
        return Err(ProviderError::Io {
            context: "criando Windows Job Object".to_string(),
            source: std::io::Error::last_os_error(),
        });
    }
    // The unnamed job is new, non-inheritable and owned solely by this handle.
    let job = unsafe { OwnedHandle::from_raw_handle(handle) };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let configured = unsafe {
        SetInformationJobObject(
            handle,
            JobObjectExtendedLimitInformation,
            &limits as *const _ as *const std::ffi::c_void,
            std::mem::size_of_val(&limits) as u32,
        )
    };
    if configured == 0 {
        return Err(ProviderError::Io {
            context: "configurando Windows Job Object".to_string(),
            source: std::io::Error::last_os_error(),
        });
    }
    if unsafe { AssignProcessToJobObject(handle, process) } == 0 {
        return Err(ProviderError::Io {
            context: "associando processo filho ao Windows Job Object".to_string(),
            source: std::io::Error::last_os_error(),
        });
    }
    Ok(job)
}
