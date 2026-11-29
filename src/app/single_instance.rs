//! Named mutexes so that only one resident instance runs, and only one
//! one-shot capture runs at a time (otherwise pressing the shortcut twice
//! would make the second instance capture the first one's overlay).

use windows::{
    Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE},
    Win32::System::Threading::CreateMutexW,
    core::w,
};

pub struct InstanceGuard(HANDLE);

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Returns None if another instance of the same kind already holds the mutex.
pub fn acquire(once: bool) -> Option<InstanceGuard> {
    let name = if once {
        w!("Local\\SmoothScreenshot.Once")
    } else {
        w!("Local\\SmoothScreenshot.Resident")
    };
    unsafe {
        let handle = CreateMutexW(None, true, name).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            return None;
        }
        Some(InstanceGuard(handle))
    }
}
