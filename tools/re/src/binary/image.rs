//! A PE image read once from disk: its sections, the exception table's list of
//! functions, and its bytes either as the file holds them (`read`) or as the loader
//! lays them out (`mapped`), so an RVA indexes either directly.
//!
//! msedge.dll's .text holds no base relocation at all (every address in code is
//! RIP-relative), so nothing here needs to apply one.

use std::borrow::Cow;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::binary::bytes::{u16_at, u32_at};
use crate::error::{Error, Result};

const PE_POINTER_OFFSET: usize = 0x3C;
const SECTION_COUNT_OFFSET: usize = 6;
const OPTIONAL_HEADER_SIZE_OFFSET: usize = 20;
const OPTIONAL_HEADER_OFFSET: usize = 24;
const SIZE_OF_IMAGE_OFFSET: usize = 56;
const SIZE_OF_HEADERS_OFFSET: usize = 60;
const DATA_DIRECTORIES_OFFSET: usize = 112;
const DATA_DIRECTORY_SIZE: usize = 8;
const SECTION_HEADER_SIZE: usize = 40;
const SECTION_NAME_LENGTH: usize = 8;
const SECTION_SIZES_OFFSET: usize = 8;
const SECTION_FLAGS_OFFSET: usize = 36;
const RUNTIME_FUNCTION_SIZE: usize = 12;
const EXECUTABLE_FLAG: u32 = 0x2000_0000;
const TEXT_SECTION_NAME: &str = ".text";

/// The data directories this tool reads.
#[derive(Clone, Copy)]
pub(crate) enum DataDirectory {
    /// The exception table (.pdata).
    Exception,
    /// The debug directory (the `CodeView` record names the PDB).
    Debug,
}

impl DataDirectory {
    const fn index(self) -> usize {
        match self {
            Self::Exception => 3,
            Self::Debug => 6,
        }
    }
}

/// One section header.
#[derive(Clone, Debug)]
pub(crate) struct Section {
    pub(crate) name: String,
    pub(crate) virtual_address: u32,
    pub(crate) virtual_size: u32,
    pub(crate) raw_offset: u32,
    pub(crate) raw_size: u32,
    flags: u32,
}

impl Section {
    pub(crate) fn is_executable(&self) -> bool {
        self.flags & EXECUTABLE_FLAG != 0
    }

    /// The bytes of the section the file holds and the loader maps.
    fn mapped_length(&self) -> u32 {
        self.virtual_size.min(self.raw_size)
    }

    fn contains(&self, rva: u32) -> bool {
        let end = u64::from(self.virtual_address) + u64::from(self.mapped_length());
        self.virtual_address <= rva && u64::from(rva) < end
    }
}

/// A PE image on disk.
pub(crate) struct PeImage {
    pub(crate) path: PathBuf,
    pub(crate) file: Vec<u8>,
    pub(crate) sections: Vec<Section>,
    text: Section,
    optional_header: usize,
    size_of_image: u32,
    size_of_headers: u32,
    /// The exception table: the image's own list of function entry points and ends,
    /// the same on every build and needing no PDB. Sorted by start.
    pub(crate) function_starts: Vec<u32>,
    pub(crate) function_ends: Vec<u32>,
    pub(crate) function_start_set: HashSet<u32>,
}

impl PeImage {
    pub(crate) fn open(path: &Path) -> Result<Self> {
        let file =
            fs::read(path).map_err(|error| Error::new(format!("{}: {error}", path.display())))?;
        let pe_offset = usize::try_from(u32_at(&file, PE_POINTER_OFFSET)?)?;
        let section_count = usize::from(u16_at(&file, pe_offset + SECTION_COUNT_OFFSET)?);
        let optional_size = usize::from(u16_at(&file, pe_offset + OPTIONAL_HEADER_SIZE_OFFSET)?);
        let optional_header = pe_offset + OPTIONAL_HEADER_OFFSET;
        let table = optional_header + optional_size;
        let sections = (0..section_count)
            .map(|index| read_section(&file, table + index * SECTION_HEADER_SIZE))
            .collect::<Result<Vec<_>>>()?;
        let text = sections
            .iter()
            .find(|section| section.name == TEXT_SECTION_NAME)
            .cloned()
            .ok_or_else(|| Error::new(format!("{} has no .text", path.display())))?;
        let mut image = Self {
            path: path.to_path_buf(),
            size_of_image: u32_at(&file, optional_header + SIZE_OF_IMAGE_OFFSET)?,
            size_of_headers: u32_at(&file, optional_header + SIZE_OF_HEADERS_OFFSET)?,
            file,
            sections,
            text,
            optional_header,
            function_starts: Vec::new(),
            function_ends: Vec::new(),
            function_start_set: HashSet::new(),
        };
        image.read_exception_table()?;
        Ok(image)
    }

    fn read_exception_table(&mut self) -> Result<()> {
        let (rva, size) = self.data_directory(DataDirectory::Exception)?;
        let Some(offset) = self.offset_of(rva) else {
            return Ok(());
        };
        let count = usize::try_from(size)? / RUNTIME_FUNCTION_SIZE;
        let mut starts = Vec::with_capacity(count);
        let mut ends = Vec::with_capacity(count);
        for index in 0..count {
            let position = offset + index * RUNTIME_FUNCTION_SIZE;
            starts.push(u32_at(&self.file, position)?);
            ends.push(u32_at(&self.file, position + 4)?);
        }
        self.function_start_set = starts.iter().copied().collect();
        self.function_starts = starts;
        self.function_ends = ends;
        Ok(())
    }

    /// The RVA and size a data directory names.
    pub(crate) fn data_directory(&self, directory: DataDirectory) -> Result<(u32, u32)> {
        let position = self.optional_header
            + DATA_DIRECTORIES_OFFSET
            + directory.index() * DATA_DIRECTORY_SIZE;
        Ok((
            u32_at(&self.file, position)?,
            u32_at(&self.file, position + 4)?,
        ))
    }

    pub(crate) fn text(&self) -> &Section {
        &self.text
    }

    pub(crate) fn section_of(&self, rva: u32) -> Option<&Section> {
        self.sections.iter().find(|section| section.contains(rva))
    }

    pub(crate) fn is_code(&self, rva: u32) -> bool {
        self.section_of(rva).is_some_and(Section::is_executable)
    }

    /// The file offset of an RVA; `None` when no section's raw data holds it.
    pub(crate) fn offset_of(&self, rva: u32) -> Option<usize> {
        let section = self.section_of(rva)?;
        usize::try_from(section.raw_offset + (rva - section.virtual_address)).ok()
    }

    /// Up to `length` bytes at `rva`, cut at the end of its section's raw data; empty
    /// when no section holds it.
    pub(crate) fn read(&self, rva: u32, length: usize) -> &[u8] {
        let Some(section) = self.section_of(rva) else {
            return &[];
        };
        let offset = u64::from(section.raw_offset) + u64::from(rva - section.virtual_address);
        let section_end = u64::from(section.raw_offset) + u64::from(section.raw_size);
        let end = (offset + u64::try_from(length).unwrap_or(u64::MAX)).min(section_end);
        let (Ok(offset), Ok(end)) = (usize::try_from(offset), usize::try_from(end)) else {
            return &[];
        };
        self.file
            .get(offset..end.min(self.file.len()))
            .unwrap_or(&[])
    }

    pub(crate) fn size_of_image(&self) -> u32 {
        self.size_of_image
    }

    /// Up to `length` bytes at `rva` of the image as the loader maps it: headers, then
    /// each section's raw data at its address, zeros between. Borrowed when one
    /// section holds them all.
    pub(crate) fn mapped(&self, rva: u32, length: usize) -> Cow<'_, [u8]> {
        if rva >= self.size_of_image {
            return Cow::Borrowed(&[]);
        }
        let available = usize::try_from(self.size_of_image - rva).unwrap_or(usize::MAX);
        let length = length.min(available);
        let end = u64::from(rva) + u64::try_from(length).unwrap_or(u64::MAX);
        let holder = self.sections.iter().rev().find(|section| {
            let section_end =
                u64::from(section.virtual_address) + u64::from(section.mapped_length());
            section.virtual_address <= rva && end <= section_end
        });
        if let Some(section) = holder {
            let offset = u64::from(section.raw_offset) + u64::from(rva - section.virtual_address);
            if let Ok(offset) = usize::try_from(offset) {
                if let Some(bytes) = self.file.get(offset..offset + length) {
                    return Cow::Borrowed(bytes);
                }
            }
        }
        Cow::Owned(self.mapped_copy(rva, length))
    }

    fn mapped_copy(&self, rva: u32, length: usize) -> Vec<u8> {
        let mut bytes = vec![0; length];
        let start = u64::from(rva);
        let regions = std::iter::once((0, 0, self.size_of_headers)).chain(
            self.sections.iter().map(|section| {
                (
                    section.virtual_address,
                    section.raw_offset,
                    section.mapped_length(),
                )
            }),
        );
        for (address, raw_offset, size) in regions {
            copy_overlap(&mut bytes, start, &self.file, (address, raw_offset, size));
        }
        bytes
    }

    /// The index of the function whose unwind range holds `rva`.
    fn function_containing(&self, rva: u32) -> Option<usize> {
        let index = self
            .function_starts
            .partition_point(|&start| start <= rva)
            .checked_sub(1)?;
        let end = *self.function_ends.get(index)?;
        let is_inside_function = rva < end;
        if !is_inside_function {
            return None;
        }
        Some(index)
    }

    /// The start of the function whose unwind range holds `rva`.
    pub(crate) fn function_start(&self, rva: u32) -> Option<u32> {
        self.function_starts
            .get(self.function_containing(rva)?)
            .copied()
    }

    /// The end of the function whose unwind range holds `rva`.
    pub(crate) fn function_end(&self, rva: u32) -> Option<u32> {
        self.function_ends
            .get(self.function_containing(rva)?)
            .copied()
    }

    /// The end of the function that starts exactly at `start`, per the exception table.
    pub(crate) fn listed_function_end(&self, start: u32) -> Option<u32> {
        let index = self.function_starts.binary_search(&start).ok()?;
        self.function_ends.get(index).copied()
    }

    /// The nearest listed function start at or below `rva`, whether or not its unwind
    /// range reaches it.
    pub(crate) fn nearest_start_below(&self, rva: u32) -> Option<u32> {
        let index = self
            .function_starts
            .partition_point(|&start| start <= rva)
            .checked_sub(1)?;
        self.function_starts.get(index).copied()
    }
}

/// Copies the part of one mapped region (address, file offset, size) that overlaps
/// `bytes`, which starts at RVA `start`.
fn copy_overlap(bytes: &mut [u8], start: u64, file: &[u8], region: (u32, u32, u32)) {
    let (address, raw_offset, size) = region;
    let end = start + u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    let region_start = u64::from(address);
    let region_end = region_start + u64::from(size);
    let from = start.max(region_start);
    let to = end.min(region_end);
    if from >= to {
        return;
    }
    let source = u64::from(raw_offset) + (from - region_start);
    let (Ok(source), Ok(target), Ok(count)) = (
        usize::try_from(source),
        usize::try_from(from - start),
        usize::try_from(to - from),
    ) else {
        return;
    };
    let (Some(destination), Some(origin)) = (
        bytes.get_mut(target..target + count),
        file.get(source..source + count),
    ) else {
        return;
    };
    destination.copy_from_slice(origin);
}

fn read_section(file: &[u8], position: usize) -> Result<Section> {
    let name_bytes = file
        .get(position..position + SECTION_NAME_LENGTH)
        .ok_or_else(|| Error::new("section table runs past the file"))?;
    let name = String::from_utf8_lossy(name_bytes)
        .trim_end_matches('\0')
        .to_owned();
    Ok(Section {
        name,
        virtual_size: u32_at(file, position + SECTION_SIZES_OFFSET)?,
        virtual_address: u32_at(file, position + SECTION_SIZES_OFFSET + 4)?,
        raw_size: u32_at(file, position + SECTION_SIZES_OFFSET + 8)?,
        raw_offset: u32_at(file, position + SECTION_SIZES_OFFSET + 12)?,
        flags: u32_at(file, position + SECTION_FLAGS_OFFSET)?,
    })
}
