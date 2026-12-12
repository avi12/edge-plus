//! A thin dbghelp session over msedge.dll's public PDB: symbols by mask, by name and
//! by address, undecorated names, and the member layout of a type. The only FFI of the
//! tool; dbghelp is single-threaded, so one session is used at a time.

use std::ffi::{c_void, CString};
use std::mem::size_of;

use windows::core::{BOOL, PCSTR, PWSTR};
use windows::Win32::Foundation::{LocalFree, HANDLE, HLOCAL};
use windows::Win32::System::Diagnostics::Debug::{
    SymCleanup, SymEnumSymbols, SymFromAddr, SymFromName, SymGetTypeFromName, SymGetTypeInfo,
    SymInitialize, SymLoadModuleEx, SymSetOptions, UnDecorateSymbolName, IMAGEHLP_SYMBOL_TYPE_INFO,
    SYMBOL_INFO, SYMOPT_DEBUG, SYMOPT_UNDNAME, TI_FINDCHILDREN, TI_GET_CHILDRENCOUNT,
    TI_GET_LENGTH, TI_GET_OFFSET, TI_GET_SYMNAME, TI_GET_SYMTAG, TI_GET_TYPEID,
};
use windows::Win32::System::Threading::GetCurrentProcess;

use crate::disasm::instructions::IMAGE_BASE;
use crate::error::{Error, Result};

/// Larger than msedge.dll's `SizeOfImage`; dbghelp wants a size when only a PDB is loaded.
const PDB_ONLY_IMAGE_SPAN: u32 = 0x2000_0000;
const MAXIMUM_NAME_LENGTH: u32 = 4000;
const MODULE_NAME: &str = "msedge.dll";
const PDB_EXTENSION: &str = ".pdb";
/// `UNDNAME_NAME_ONLY`: the name without its signature, as the C# wrapper asked for.
const UNDECORATE_NAME_ONLY: u32 = 0x1000;
const UNDECORATED_LENGTH: usize = 1024;
const DECORATED_PREFIX: char = '?';
const SYM_TAG_DATA: u32 = 7;
const SYM_TAG_POINTER_TYPE: u32 = 14;

/// A symbol: its RVA, recorded size and name.
pub(crate) struct Symbol {
    pub(crate) rva: u64,
    pub(crate) size: u32,
    pub(crate) name: String,
}

/// A data member of a type.
pub(crate) struct Member {
    pub(crate) offset: u32,
    pub(crate) size: u64,
    pub(crate) name: String,
    pub(crate) type_name: String,
}

/// An open dbghelp session, cleaned up when dropped.
pub(crate) struct Dbghelp {
    process: HANDLE,
}

/// A `SYMBOL_INFO` with room for a long name, 8-byte aligned.
struct SymbolBuffer(Vec<u64>);

impl SymbolBuffer {
    fn new() -> Self {
        let bytes = size_of::<SYMBOL_INFO>() + usize::try_from(MAXIMUM_NAME_LENGTH).unwrap_or(0);
        let mut buffer = Self(vec![0; bytes.div_ceil(size_of::<u64>())]);
        let info = buffer.info_mut();
        info.SizeOfStruct = u32::try_from(size_of::<SYMBOL_INFO>()).unwrap_or(0);
        info.MaxNameLen = MAXIMUM_NAME_LENGTH;
        buffer
    }

    fn info_mut(&mut self) -> &mut SYMBOL_INFO {
        // SAFETY: the buffer is 8-byte aligned and larger than SYMBOL_INFO, which is
        // plain old data that any bit pattern (here zeros) is valid for.
        unsafe { &mut *self.0.as_mut_ptr().cast::<SYMBOL_INFO>() }
    }

    fn info(&mut self) -> *mut SYMBOL_INFO {
        self.0.as_mut_ptr().cast::<SYMBOL_INFO>()
    }
}

/// Reads the symbol dbghelp filled in.
///
/// # Safety
/// `info` must point at a `SYMBOL_INFO` whose name holds `NameLen` bytes.
unsafe fn read_symbol(info: *const SYMBOL_INFO) -> Symbol {
    // SAFETY: the caller hands a valid SYMBOL_INFO.
    let info = unsafe { &*info };
    let length = usize::try_from(info.NameLen.min(MAXIMUM_NAME_LENGTH)).unwrap_or(0);
    // SAFETY: dbghelp wrote NameLen bytes of name in the space past the struct.
    let name = unsafe { std::slice::from_raw_parts(info.Name.as_ptr().cast::<u8>(), length) };
    Symbol {
        rva: info.Address.wrapping_sub(IMAGE_BASE),
        size: info.Size,
        name: String::from_utf8_lossy(name).into_owned(),
    }
}

unsafe extern "system" fn collect_symbol(
    info: *const SYMBOL_INFO,
    _size: u32,
    context: *const c_void,
) -> BOOL {
    // SAFETY: SymEnumSymbols hands back the context `enumerate` passed: its Vec.
    let found = unsafe { &mut *context.cast_mut().cast::<Vec<Symbol>>() };
    // SAFETY: dbghelp passes a filled SYMBOL_INFO for each symbol.
    let address = unsafe { (*info).Address };
    if address >= IMAGE_BASE {
        // SAFETY: as above.
        found.push(unsafe { read_symbol(info) });
    }
    BOOL::from(true)
}

fn c_string(text: &str) -> Result<CString> {
    CString::new(text).map_err(|error| Error::new(error.to_string()))
}

impl Dbghelp {
    /// A PDB path loads with no image (the build may be gone); otherwise the image is
    /// loaded and its PDB found in the cache folder. `is_decorated` keeps raw names.
    pub(crate) fn open(pdb_or_image: &str, cache_folder: &str, is_decorated: bool) -> Result<Self> {
        let undecorate = if is_decorated { 0 } else { SYMOPT_UNDNAME };
        let is_pdb = pdb_or_image.to_lowercase().ends_with(PDB_EXTENSION);
        // SAFETY: the pseudo-handle of this process is always valid.
        let process = unsafe { GetCurrentProcess() };
        let search_path = c_string(cache_folder)?;
        let source = c_string(pdb_or_image)?;
        let module = c_string(MODULE_NAME)?;
        // SAFETY: SymSetOptions only sets process-wide flags.
        unsafe { SymSetOptions(undecorate | SYMOPT_DEBUG) };
        let search = if is_pdb {
            PCSTR::null()
        } else {
            PCSTR(search_path.as_ptr().cast())
        };
        // SAFETY: the strings live until the calls return.
        unsafe { SymInitialize(process, search, false) }
            .map_err(|error| Error::new(format!("SymInitialize failed: {error}")))?;
        let session = Self { process };
        let (module_name, span) = if is_pdb {
            (PCSTR(module.as_ptr().cast()), PDB_ONLY_IMAGE_SPAN)
        } else {
            (PCSTR::null(), 0)
        };
        // SAFETY: as above; the session cleans up on drop if this fails.
        let loaded = unsafe {
            SymLoadModuleEx(
                process,
                None,
                PCSTR(source.as_ptr().cast()),
                module_name,
                IMAGE_BASE,
                span,
                None,
                None,
            )
        };
        if loaded == 0 {
            return Err(Error::new(format!(
                "SymLoadModuleEx failed: {}",
                std::io::Error::last_os_error()
            )));
        }
        Ok(session)
    }

    /// Every symbol matching the mask ("*" for all), at or above the image base, in
    /// dbghelp's order.
    pub(crate) fn enumerate(&self, mask: &str) -> Result<Vec<Symbol>> {
        let mut found: Vec<Symbol> = Vec::new();
        let mask = c_string(mask)?;
        let context: *const c_void = std::ptr::from_mut(&mut found).cast();
        // SAFETY: the callback only casts the context back to this Vec, which outlives
        // the call; the mask lives until it returns.
        let enumerated = unsafe {
            SymEnumSymbols(
                self.process,
                IMAGE_BASE,
                PCSTR(mask.as_ptr().cast()),
                Some(collect_symbol),
                Some(context),
            )
        };
        // A mask that matches nothing fails the call; that is an empty result.
        drop(enumerated);
        Ok(found)
    }

    pub(crate) fn symbol_named(&self, name: &str) -> Result<Option<Symbol>> {
        let name = c_string(name)?;
        let mut buffer = SymbolBuffer::new();
        // SAFETY: the buffer has room for the name; the string lives until the call returns.
        let found =
            unsafe { SymFromName(self.process, PCSTR(name.as_ptr().cast()), buffer.info()) };
        // SAFETY: on success dbghelp filled the buffer.
        Ok(found.ok().map(|()| unsafe { read_symbol(buffer.info()) }))
    }

    /// The symbol covering the RVA, with the displacement into it.
    pub(crate) fn symbol_at(&self, rva: u64) -> Option<(Symbol, u64)> {
        let mut buffer = SymbolBuffer::new();
        let mut displacement = 0_u64;
        // SAFETY: the buffer and displacement outlive the call.
        let found = unsafe {
            SymFromAddr(
                self.process,
                IMAGE_BASE + rva,
                Some(&raw mut displacement),
                buffer.info(),
            )
        };
        // SAFETY: on success dbghelp filled the buffer.
        found
            .ok()
            .map(|()| (unsafe { read_symbol(buffer.info()) }, displacement))
    }

    fn read_u64(&self, type_id: u32, info: IMAGEHLP_SYMBOL_TYPE_INFO) -> Option<u64> {
        let mut value = 0_u64;
        // SAFETY: dbghelp writes at most 8 bytes for these queries.
        let found = unsafe {
            SymGetTypeInfo(
                self.process,
                IMAGE_BASE,
                type_id,
                info,
                std::ptr::from_mut(&mut value).cast(),
            )
        };
        found.ok().map(|()| value)
    }

    fn read_u32(&self, type_id: u32, info: IMAGEHLP_SYMBOL_TYPE_INFO) -> Option<u32> {
        self.read_u64(type_id, info)
            .map(|value| u32::try_from(value & u64::from(u32::MAX)).unwrap_or(0))
    }

    fn read_name(&self, type_id: u32) -> Option<String> {
        let mut text = PWSTR::null();
        // SAFETY: dbghelp stores a LocalAlloc'd wide string pointer.
        let found = unsafe {
            SymGetTypeInfo(
                self.process,
                IMAGE_BASE,
                type_id,
                TI_GET_SYMNAME,
                std::ptr::from_mut(&mut text).cast(),
            )
        };
        if found.is_err() || text.is_null() {
            return None;
        }
        // SAFETY: the string is zero-terminated; it is freed once copied.
        let name = unsafe { text.to_string() }.ok();
        // SAFETY: dbghelp allocated it with LocalAlloc.
        unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
        name
    }

    fn type_name(&self, type_id: u32) -> String {
        if let Some(name) = self.read_name(type_id) {
            return name;
        }
        let tag = self.read_u32(type_id, TI_GET_SYMTAG);
        if tag == Some(SYM_TAG_POINTER_TYPE) {
            if let Some(pointee) = self.read_u32(type_id, TI_GET_TYPEID) {
                return format!("{}*", self.type_name(pointee));
            }
        }
        let tag = tag.map_or_default(|tag| tag.to_string());
        let length = self
            .read_u64(type_id, TI_GET_LENGTH)
            .map_or_default(|length| length.to_string());
        format!("tag{tag}(len={length})")
    }

    /// The data members of a type with their offsets, and its size; `None` when the PDB
    /// has no such type.
    pub(crate) fn members(&self, type_name: &str) -> Result<Option<(Vec<Member>, Option<u64>)>> {
        let name = c_string(type_name)?;
        let mut buffer = SymbolBuffer::new();
        // SAFETY: the buffer has room for the name; the string outlives the call.
        let found = unsafe {
            SymGetTypeFromName(
                self.process,
                IMAGE_BASE,
                PCSTR(name.as_ptr().cast()),
                buffer.info(),
            )
        };
        if found.is_err() {
            return Ok(None);
        }
        let type_id = buffer.info_mut().TypeIndex;
        let length = self.read_u64(type_id, TI_GET_LENGTH);
        let count = self.read_u32(type_id, TI_GET_CHILDRENCOUNT).unwrap_or(0);
        let mut members = Vec::new();
        if count == 0 {
            return Ok(Some((members, length)));
        }
        // TI_FINDCHILDREN_PARAMS: count, start, then the ids.
        let mut children = vec![0_u32; 2 + usize::try_from(count)?];
        if let Some(slot) = children.first_mut() {
            *slot = count;
        }
        // SAFETY: the buffer holds the header and `count` ids.
        let listed = unsafe {
            SymGetTypeInfo(
                self.process,
                IMAGE_BASE,
                type_id,
                TI_FINDCHILDREN,
                children.as_mut_ptr().cast(),
            )
        };
        if listed.is_err() {
            return Ok(Some((members, length)));
        }
        for &child in children.iter().skip(2) {
            if self.read_u32(child, TI_GET_SYMTAG) != Some(SYM_TAG_DATA) {
                continue;
            }
            let Some(offset) = self.read_u32(child, TI_GET_OFFSET) else {
                continue;
            };
            let member_type = self.read_u32(child, TI_GET_TYPEID);
            members.push(Member {
                offset,
                name: self.read_name(child).unwrap_or_default(),
                type_name: member_type
                    .map_or_else(|| "?".to_owned(), |member_type| self.type_name(member_type)),
                size: member_type
                    .and_then(|member_type| self.read_u64(member_type, TI_GET_LENGTH))
                    .unwrap_or(0),
            });
        }
        Ok(Some((members, length)))
    }
}

impl Drop for Dbghelp {
    fn drop(&mut self) {
        // SAFETY: the session initialized this process's symbol handler.
        let cleaned = unsafe { SymCleanup(self.process) };
        drop(cleaned);
    }
}

/// A decorated (`?...`) name as dbghelp undecorates it to the bare name; any other name
/// as it is.
pub(crate) fn undecorate(name: &str) -> String {
    if !name.starts_with(DECORATED_PREFIX) {
        return name.to_owned();
    }
    let Ok(decorated) = CString::new(name) else {
        return name.to_owned();
    };
    let mut output = vec![0_u8; UNDECORATED_LENGTH];
    // SAFETY: the name is zero-terminated and the output has its stated length.
    let length = unsafe {
        UnDecorateSymbolName(
            PCSTR(decorated.as_ptr().cast()),
            &mut output,
            UNDECORATE_NAME_ONLY,
        )
    };
    let length = usize::try_from(length).unwrap_or(0);
    if length == 0 {
        return name.to_owned();
    }
    String::from_utf8_lossy(output.get(..length).unwrap_or(&[])).into_owned()
}
