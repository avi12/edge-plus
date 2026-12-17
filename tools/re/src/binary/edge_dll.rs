//! Where the msedge.dll under analysis lives, its file version, and the PDB name and
//! symbol-server key its `CodeView` debug entry names.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use crate::binary::bytes::u32_at;
use crate::binary::image::{DataDirectory, PeImage};
use crate::error::{Error, Result};

/// Edge's install folder; each version is a folder in it.
pub(crate) const APPLICATION_FOLDER: &str = r"C:\Program Files (x86)\Microsoft\Edge\Application";
const DLL_NAME: &str = "msedge.dll";
const DLL_OVERRIDE_VARIABLE: &str = "MSEDGE_DLL";
const SYMBOL_SERVER: &str = "https://msdl.microsoft.com/download/symbols";
const DEBUG_ENTRY_SIZE: usize = 28;
const DEBUG_TYPE_OFFSET: usize = 12;
const DEBUG_POINTER_OFFSET: usize = 24;
const CODE_VIEW_TYPE: u32 = 2;
const CODE_VIEW_SIGNATURE: &[u8] = b"RSDS";
const GUID_LENGTH: usize = 16;
const FIXED_FILE_INFO_SIGNATURE: [u8; 4] = [0xBD, 0x04, 0xEF, 0xFE];
const FILE_VERSION_OFFSET: usize = 8;
const RESOURCE_SECTION_NAME: &str = ".rsrc";
const HALF_WORD_BITS: u32 = 16;
const LOW_HALF_MASK: u32 = 0xFFFF;

/// The single home of the DLL's path for the tool. `MSEDGE_DLL` overrides it (to
/// point at a copy of an older build); otherwise the highest installed version wins.
pub(crate) fn edge_dll() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os(DLL_OVERRIDE_VARIABLE).filter(|path| !path.is_empty()) {
        return Ok(PathBuf::from(path));
    }
    let mut best: Option<(Vec<u64>, PathBuf)> = None;
    for folder in fs::read_dir(APPLICATION_FOLDER)?.flatten() {
        let name = folder.file_name().to_string_lossy().into_owned();
        let Some(version) = parse_version(&name) else {
            continue;
        };
        let dll = folder.path().join(DLL_NAME);
        let is_newer_dll = dll.is_file() && best.as_ref().is_none_or(|(known, _)| version > *known);
        if is_newer_dll {
            best = Some((version, dll));
        }
    }
    best.map(|(_, dll)| dll)
        .ok_or_else(|| Error::new(format!("no msedge.dll under {APPLICATION_FOLDER}")))
}

/// The given dll, else [`edge_dll`].
pub(crate) fn image_or_default(dll: Option<&Path>) -> Result<PeImage> {
    match dll {
        Some(dll) => PeImage::open(dll),
        None => PeImage::open(&edge_dll()?),
    }
}

/// The dll of an installed version.
pub(crate) fn installed_dll(version: &str) -> PathBuf {
    Path::new(APPLICATION_FOLDER).join(version).join(DLL_NAME)
}

/// "1.2.3.4" as numbers; `None` unless every part is one.
fn parse_version(text: &str) -> Option<Vec<u64>> {
    let parts: Vec<u64> = text
        .split('.')
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    let is_version = parts.len() >= 2;
    is_version.then_some(parts)
}

/// The PDB file name and symbol-server key of an image.
pub(crate) struct PdbKey {
    pub(crate) name: String,
    pub(crate) key: String,
}

impl PdbKey {
    pub(crate) fn url(&self) -> String {
        format!("{SYMBOL_SERVER}/{0}/{1}/{0}", self.name, self.key)
    }
}

/// The PDB name and key of the `CodeView` debug entry.
pub(crate) fn pdb_key(image: &PeImage) -> Result<PdbKey> {
    let missing = || {
        Error::new(format!(
            "{} has no CodeView debug entry.",
            image.path.display()
        ))
    };
    let (rva, size) = image.data_directory(DataDirectory::Debug)?;
    let directory = image.offset_of(rva).ok_or_else(missing)?;
    let count = usize::try_from(size)? / DEBUG_ENTRY_SIZE;
    for index in 0..count {
        let entry = directory + index * DEBUG_ENTRY_SIZE;
        if u32_at(&image.file, entry + DEBUG_TYPE_OFFSET)? != CODE_VIEW_TYPE {
            continue;
        }
        let data = usize::try_from(u32_at(&image.file, entry + DEBUG_POINTER_OFFSET)?)?;
        return read_code_view(&image.file, data);
    }
    Err(missing())
}

fn read_code_view(file: &[u8], data: usize) -> Result<PdbKey> {
    let signature_end = data + CODE_VIEW_SIGNATURE.len();
    let is_code_view = file.get(data..signature_end) == Some(CODE_VIEW_SIGNATURE);
    if !is_code_view {
        return Err(Error::new("the CodeView entry is not RSDS"));
    }
    let guid = file
        .get(signature_end..signature_end + GUID_LENGTH)
        .ok_or_else(|| Error::new("the CodeView entry is cut off"))?;
    let age = u32_at(file, signature_end + GUID_LENGTH)?;
    let path_start = signature_end + GUID_LENGTH + 4;
    let path_bytes = file.get(path_start..).unwrap_or(&[]);
    let path_end = path_bytes
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(path_bytes.len());
    let path = String::from_utf8_lossy(path_bytes.get(..path_end).unwrap_or(&[])).into_owned();
    let name = path.rsplit(['\\', '/']).next().unwrap_or(&path).to_owned();
    Ok(PdbKey {
        name,
        key: format!("{}{age:X}", guid_text(guid)),
    })
}

/// A GUID the way .NET's `ToString("N")` writes it, upper-cased: the first three
/// fields little-endian, the last eight bytes in order.
fn guid_text(guid: &[u8]) -> String {
    let order = [3, 2, 1, 0, 5, 4, 7, 6, 8, 9, 10, 11, 12, 13, 14, 15];
    let mut text = String::with_capacity(order.len() * 2);
    for byte in order.iter().filter_map(|&index| guid.get(index)) {
        let _ = write!(text, "{byte:02X}");
    }
    text
}

/// The file version of the image's `VS_FIXEDFILEINFO`, "major.minor.build.private".
pub(crate) fn file_version(image: &PeImage) -> Result<String> {
    let missing = || Error::new(format!("{} has no version resource", image.path.display()));
    let section = image
        .sections
        .iter()
        .find(|section| section.name == RESOURCE_SECTION_NAME)
        .ok_or_else(missing)?;
    let start = usize::try_from(section.raw_offset)?;
    let end = start + usize::try_from(section.raw_size)?;
    let resources = image
        .file
        .get(start..end.min(image.file.len()))
        .ok_or_else(missing)?;
    let position =
        memchr::memmem::find(resources, &FIXED_FILE_INFO_SIGNATURE).ok_or_else(missing)?;
    let most = u32_at(resources, position + FILE_VERSION_OFFSET)?;
    let least = u32_at(resources, position + FILE_VERSION_OFFSET + 4)?;
    Ok(format!(
        "{}.{}.{}.{}",
        most >> HALF_WORD_BITS,
        most & LOW_HALF_MASK,
        least >> HALF_WORD_BITS,
        least & LOW_HALF_MASK
    ))
}
