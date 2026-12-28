//! What a Media Foundation decoder is fed with. The library is loaded only when it is needed:
//! Windows editions without Media Foundation don't have it, and linking it would stop the DLL
//! loading there.

use std::ffi::c_void;
use std::mem::transmute;
use std::ptr;

use windows::Win32::Foundation::{E_NOTIMPL, FreeLibrary, HMODULE};
use windows::Win32::Media::MediaFoundation::{IMFMediaBuffer, IMFMediaType, IMFSample};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::core::{HRESULT, Interface, PCSTR, Result, s, w};

type CreateObject = unsafe extern "system" fn(object: *mut *mut c_void) -> HRESULT;
type CreateBuffer = unsafe extern "system" fn(length: u32, buffer: *mut *mut c_void) -> HRESULT;

/// The library, loaded as long as this lives. Everything made with it must be gone before.
#[derive(Debug)]
pub(super) struct MediaFoundation {
    create_media_type: CreateObject,
    create_sample: CreateObject,
    create_memory_buffer: CreateBuffer,
    _library: Library,
}

#[derive(Debug)]
struct Library(HMODULE);

impl Drop for Library {
    fn drop(&mut self) {
        // SAFETY: loaded by `MediaFoundation::load`, freed once. That it fails changes nothing.
        let _freed = unsafe { FreeLibrary(self.0) };
    }
}

impl Library {
    fn function(&self, name: PCSTR) -> Result<unsafe extern "system" fn() -> isize> {
        // SAFETY: the library is loaded, and the names are terminated literals.
        unsafe { GetProcAddress(self.0, name) }.ok_or_else(|| E_NOTIMPL.into())
    }
}

impl MediaFoundation {
    pub(super) fn load() -> Result<Self> {
        // SAFETY: the name is a terminated literal, looked for in Windows' own folder alone.
        let library =
            unsafe { LoadLibraryExW(w!("mfplat.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }?;
        let library = Library(library);
        let create_media_type = library.function(s!("MFCreateMediaType"))?;
        let create_sample = library.function(s!("MFCreateSample"))?;
        let create_memory_buffer = library.function(s!("MFCreateMemoryBuffer"))?;
        // SAFETY: the signatures are those of the functions' documentation.
        unsafe {
            Ok(Self {
                create_media_type: transmute::<unsafe extern "system" fn() -> isize, CreateObject>(
                    create_media_type,
                ),
                create_sample: transmute::<unsafe extern "system" fn() -> isize, CreateObject>(
                    create_sample,
                ),
                create_memory_buffer: transmute::<unsafe extern "system" fn() -> isize, CreateBuffer>(
                    create_memory_buffer,
                ),
                _library: library,
            })
        }
    }

    pub(super) fn new_media_type(&self) -> Result<IMFMediaType> {
        // SAFETY: the function gives an object of this interface.
        unsafe { created(|object| (self.create_media_type)(object)) }
    }

    /// A sample with `buffer` in it.
    pub(super) fn new_sample(&self, buffer: &IMFMediaBuffer) -> Result<IMFSample> {
        // SAFETY: the function gives an object of this interface.
        let sample: IMFSample = unsafe { created(|object| (self.create_sample)(object)) }?;
        // SAFETY: the sample counts the buffer.
        unsafe { sample.AddBuffer(buffer) }?;
        Ok(sample)
    }

    pub(super) fn new_buffer(&self, length: u32) -> Result<IMFMediaBuffer> {
        // SAFETY: the function gives an object of this interface.
        unsafe { created(|buffer| (self.create_memory_buffer)(length, buffer)) }
    }

    /// A buffer full of `bytes`.
    pub(super) fn new_filled_buffer(&self, bytes: &[u8]) -> Result<IMFMediaBuffer> {
        let length = u32::try_from(bytes.len())?;
        let buffer = self.new_buffer(length)?;
        let mut first = ptr::null_mut();
        // SAFETY: the buffer has room for `bytes` and is ours alone between the two calls.
        unsafe {
            buffer.Lock(&raw mut first, None, None)?;
            ptr::copy_nonoverlapping(bytes.as_ptr(), first, bytes.len());
            buffer.Unlock()?;
            buffer.SetCurrentLength(length)?;
        }
        Ok(buffer)
    }
}

/// # Safety
/// `create` must leave an object of the interface `Object` that it counted once, or fail.
unsafe fn created<Object: Interface>(
    create: impl FnOnce(*mut *mut c_void) -> HRESULT,
) -> Result<Object> {
    let mut object = ptr::null_mut();
    // SAFETY: the caller vouches for what a success leaves here.
    create(&raw mut object).and_then(|| Ok(unsafe { Object::from_raw(object) }))
}
