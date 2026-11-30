//! Memory the app and the CDM helper both map: decoded pictures cross through it, only their description through the
//! pipe. A POSIX shared memory object on Linux and macOS, a mapping of the paging file on Windows; never a file on disk.
//! None on Android, which has no CDM helper.

use std::io;
use std::sync::atomic::{AtomicU64, Ordering};

/// A shared mapping, writable from both sides. The side that created it names it; the other opens it by that name.
pub struct Shared {
    ptr: *mut u8,
    len: usize,
    name: String,
    #[cfg(all(unix, not(target_os = "android")))]
    linked: bool,
    #[cfg(windows)]
    handle: windows_sys::Win32::Foundation::HANDLE,
}

unsafe impl Send for Shared {}
unsafe impl Sync for Shared {}

/// A name no other mapping has: short enough for macOS, which allows 31 bytes.
fn fresh_name() -> String {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    let mixed = nanos ^ (u64::from(std::process::id()) << 40) ^ COUNT.fetch_add(1, Ordering::Relaxed).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    #[cfg(unix)]
    return format!("/ng-{mixed:016x}");
    #[cfg(windows)]
    return format!("Local\\nightglass-{mixed:016x}");
}

impl Shared {
    /// A new mapping of `len` bytes, zeroed.
    pub fn create(len: usize) -> io::Result<Shared> {
        let name = fresh_name();
        Self::map(name, len, true)
    }

    /// The mapping `name`, of `len` bytes, that the other side created.
    pub fn open(name: &str, len: usize) -> io::Result<Shared> {
        Self::map(name.to_string(), len, false)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Its name forgotten, once the other side has it open: nothing is left behind if either side dies.
    pub fn unlink(&mut self) {
        #[cfg(all(unix, not(target_os = "android")))]
        if std::mem::take(&mut self.linked)
            && let Ok(name) = std::ffi::CString::new(self.name.as_str())
        {
            unsafe { libc::shm_unlink(name.as_ptr()) };
        }
    }

    /// # Safety
    /// The other side must not be writing while the slice lives.
    pub unsafe fn bytes(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
    }

    /// # Safety
    /// The other side must not be reading or writing while the slice lives.
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn bytes_mut(&self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.len) }
    }

    /// Android has no POSIX shared memory, and no CDM helper to share it with: protected playback is the system's there.
    #[cfg(target_os = "android")]
    fn map(_name: String, _len: usize, _create: bool) -> io::Result<Shared> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "no shared memory on Android"))
    }

    #[cfg(all(unix, not(target_os = "android")))]
    fn map(name: String, len: usize, create: bool) -> io::Result<Shared> {
        let c_name = std::ffi::CString::new(name.as_str()).map_err(io::Error::other)?;
        let flags = if create { libc::O_CREAT | libc::O_EXCL | libc::O_RDWR } else { libc::O_RDWR };
        #[cfg(target_vendor = "apple")]
        let fd = unsafe { libc::shm_open(c_name.as_ptr(), flags, 0o600 as libc::c_uint) };
        #[cfg(not(target_vendor = "apple"))]
        let fd = unsafe { libc::shm_open(c_name.as_ptr(), flags, 0o600 as libc::mode_t) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let unlink = || {
            if create {
                unsafe { libc::shm_unlink(c_name.as_ptr()) };
            }
        };
        if create && unsafe { libc::ftruncate(fd, len as libc::off_t) } != 0 {
            let e = io::Error::last_os_error();
            unsafe { libc::close(fd) };
            unlink();
            return Err(e);
        }
        let ptr = unsafe { libc::mmap(std::ptr::null_mut(), len.max(1), libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0) };
        unsafe { libc::close(fd) };
        if ptr == libc::MAP_FAILED {
            let e = io::Error::last_os_error();
            unlink();
            return Err(e);
        }
        Ok(Shared { ptr: ptr.cast(), len, name, linked: create })
    }

    #[cfg(windows)]
    fn map(name: String, len: usize, create: bool) -> io::Result<Shared> {
        use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_ALL_ACCESS, MapViewOfFile, OpenFileMappingW, PAGE_READWRITE};
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let size = len.max(1) as u64;
        let handle = unsafe {
            if create {
                CreateFileMappingW(INVALID_HANDLE_VALUE, std::ptr::null(), PAGE_READWRITE, (size >> 32) as u32, size as u32, wide.as_ptr())
            } else {
                OpenFileMappingW(FILE_MAP_ALL_ACCESS, 0, wide.as_ptr())
            }
        };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        if create && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe { CloseHandle(handle) };
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, "mapping name taken"));
        }
        let view = unsafe { MapViewOfFile(handle, FILE_MAP_ALL_ACCESS, 0, 0, len.max(1)) };
        if view.Value.is_null() {
            let e = io::Error::last_os_error();
            unsafe { CloseHandle(handle) };
            return Err(e);
        }
        Ok(Shared { ptr: view.Value.cast(), len, name, handle })
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            unsafe { libc::munmap(self.ptr.cast(), self.len.max(1)) };
            self.unlink();
        }
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::System::Memory::{MEMORY_MAPPED_VIEW_ADDRESS, UnmapViewOfFile};
            UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.ptr.cast() });
            windows_sys::Win32::Foundation::CloseHandle(self.handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_see_the_same_bytes() {
        let mut ours = Shared::create(4096).unwrap();
        let theirs = Shared::open(ours.name(), 4096).unwrap();
        ours.unlink();
        unsafe { theirs.bytes_mut()[..3].copy_from_slice(&[7, 8, 9]) };
        assert_eq!(unsafe { &ours.bytes()[..4] }, &[7, 8, 9, 0]);
        assert!(Shared::open(ours.name(), 4096).is_err() || cfg!(windows), "an unlinked mapping can't be opened again");
    }
}
