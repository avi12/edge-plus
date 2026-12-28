//! A theme the user edits live is re-installed into the running Edge, so a
//! broken edit must be caught here rather than hot-swapped in. Its messages are
//! the user's.

use std::io::{self, Cursor, Read, Write};

use serde_json::{Map, Value};
use zip::ZipArchive;
use zip::result::ZipError;
use zip::write::{SimpleFileOptions, ZipWriter};

use crate::platform::json_text;
use crate::themes::package::manifest::{Manifest, Version};
use crate::themes::package::schema::{self, SchemaError};
use crate::ui::wording;

pub(crate) const MANIFEST_NAME: &str = "manifest.json";

/// The keys of an extension manifest that a theme is read through.
pub(crate) mod manifest_keys {
    pub(crate) const NAME: &str = "name";
    pub(crate) const VERSION: &str = "version";
    pub(crate) const THEME: &str = "theme";
    pub(crate) const DEFAULT_LOCALE: &str = "default_locale";
}

/// The manifest's texts in one language: `_locales/<locale>/messages.json`.
pub(crate) const LOCALES_FOLDER: &str = "_locales";
pub(crate) const MESSAGES_FILE: &str = "messages.json";
const MESSAGE_TOKEN_START: &str = "__MSG_";
const MESSAGE_TOKEN_END: &str = "__";
const MESSAGE_FIELD: &str = "message";

/// A manifest's text as shown: a message token (`__MSG_key__`) is looked up in
/// `messages`, None when it is not there; any other text is itself. Keys match
/// ignoring case, as Chromium does.
#[must_use]
pub(crate) fn localized<'text>(
    text: &'text str,
    messages: Option<&'text Value>,
) -> Option<&'text str> {
    let token_key = text
        .strip_prefix(MESSAGE_TOKEN_START)
        .and_then(|rest| rest.strip_suffix(MESSAGE_TOKEN_END));
    let Some(key) = token_key else {
        return Some(text);
    };
    let key = key.to_lowercase();
    messages?
        .as_object()?
        .iter()
        .filter(|(name, _)| name.to_lowercase() == key)
        .find_map(|(_, entry)| entry.get(MESSAGE_FIELD).and_then(Value::as_str))
}

const MAX_THEME_BYTES: u64 = 64 * 1024 * 1024;
const MAX_IMAGE_BYTES: u64 = 16 * 1024 * 1024;
const REVISION_PART: usize = 3;
const VERSION_SEPARATOR: char = '.';
const PNG_MAGIC: &[u8] = &[0x89, b'P', b'N', b'G'];
/// Edge refuses to decode a theme image past this ("Could not decode image"),
/// and so never installs the theme: 2560x1440 installs, 3200x1800 does not.
const MAX_IMAGE_PIXELS: u64 = 4_194_304;
const PNG_WIDTH_OFFSET: usize = 16;
const PNG_HEIGHT_OFFSET: usize = 20;
const PNG_HEADER_LENGTH: usize = 24;
const JPEG_MAGIC: &[u8] = &[0xff, 0xd8, 0xff];

/// Why a theme's files could not be used.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ThemeFileError {
    /// What is wrong with the theme, worded for the user (wording.rs).
    #[error("{0}")]
    Invalid(String),
    /// The files could not be read or written; for the log.
    #[error("{0}")]
    Unreadable(io::Error),
}

pub(crate) type ThemeFileResult<T> = Result<T, ThemeFileError>;

impl From<io::Error> for ThemeFileError {
    fn from(error: io::Error) -> Self {
        Self::Unreadable(error)
    }
}

pub(crate) fn invalid(message: impl Into<String>) -> ThemeFileError {
    ThemeFileError::Invalid(message.into())
}

type Archive<'a> = ZipArchive<Cursor<&'a [u8]>>;

/// Rejects what Edge's theme loader would trip over.
pub(crate) fn validate(zip_bytes: &[u8]) -> ThemeFileResult<()> {
    let mut archive = open(zip_bytes)?;
    let total: u64 = (0..archive.len())
        .filter_map(|index| archive.by_index_raw(index).ok().map(|entry| entry.size()))
        .sum();
    let is_too_large = total > MAX_THEME_BYTES;
    if is_too_large {
        return Err(invalid(wording::THEME_TOO_LARGE));
    }
    let manifest = read_manifest(&mut archive)?;
    if manifest.name.is_none() {
        return Err(invalid(wording::MANIFEST_HAS_NO_NAME));
    }
    if manifest.format.is_none() {
        return Err(invalid(wording::MANIFEST_HAS_NO_MANIFEST_VERSION));
    }
    if manifest.version.is_none() {
        return Err(invalid(wording::MANIFEST_HAS_NO_VERSION));
    }
    let Some(theme) = manifest.theme else {
        return Err(invalid(wording::MANIFEST_HAS_NO_THEME));
    };
    for (key, path) in theme.images.iter().flatten() {
        check_image(&mut archive, key, path)?;
    }
    Ok(())
}

/// Every re-pack needs a higher version: Edge only replaces an installed
/// extension with a newer one. The original's first three parts are kept.
pub(crate) fn revise(zip_bytes: &[u8], revision: u16) -> ThemeFileResult<(Vec<u8>, String)> {
    let mut source = open(zip_bytes)?;
    let mut raw = read_manifest_object(&mut source)?;
    let Some(Version(mut parts)) = read_manifest(&mut source)?.version else {
        return Err(invalid(wording::MANIFEST_HAS_NO_VERSION));
    };
    parts.resize(REVISION_PART, 0);
    parts.push(revision);
    let version = parts
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(&VERSION_SEPARATOR.to_string());
    raw.insert(
        manifest_keys::VERSION.to_owned(),
        Value::String(version.clone()),
    );

    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for i_entry in 0..source.len() {
        let entry = source.by_index_raw(i_entry).map_err(not_a_zip)?;
        let is_manifest = entry.name().is_ok_and(|name| name == MANIFEST_NAME);
        if is_manifest {
            continue;
        }
        writer.raw_copy_file(entry).map_err(zip_write_failed)?;
    }
    writer
        .start_file(MANIFEST_NAME, SimpleFileOptions::default())
        .map_err(zip_write_failed)?;
    writer.write_all(Value::Object(raw).to_string().as_bytes())?;
    let finished = writer.finish().map_err(zip_write_failed)?;
    Ok((finished.into_inner(), version))
}

fn open(zip_bytes: &[u8]) -> ThemeFileResult<Archive<'_>> {
    ZipArchive::new(Cursor::new(zip_bytes)).map_err(not_a_zip)
}

fn not_a_zip(_: ZipError) -> ThemeFileError {
    invalid(wording::NOT_A_ZIP)
}

/// Writing into memory fails only as an I/O failure would.
fn zip_write_failed(error: ZipError) -> ThemeFileError {
    ThemeFileError::Unreadable(io::Error::other(error))
}

fn read_entry(archive: &mut Archive<'_>, name: &str, limit: u64) -> ThemeFileResult<Vec<u8>> {
    let entry = match archive.by_name(name) {
        Ok(entry) => entry,
        Err(ZipError::FileNotFound) => return Err(invalid(wording::entry_missing(name))),
        Err(error) => return Err(not_a_zip(error)),
    };
    let is_over_limit = entry.size() > limit;
    if is_over_limit {
        return Err(invalid(wording::entry_too_large(name)));
    }
    let mut bytes = Vec::new();
    entry
        .take(limit)
        .read_to_end(&mut bytes)
        .map_err(|_| invalid(wording::NOT_A_ZIP))?;
    Ok(bytes)
}

/// `Manifest.parse(manifest.json)`: what is wrong is worded for the user.
fn read_manifest(archive: &mut Archive<'_>) -> ThemeFileResult<Manifest> {
    let bytes = manifest_bytes(archive)?;
    schema::parse::<Manifest>(&bytes).map_err(|error| match error {
        SchemaError::Syntax { line } => invalid(wording::manifest_not_json_at(line)),
        SchemaError::Shape { path, .. } if path == "." => invalid(wording::MANIFEST_NOT_AN_OBJECT),
        shape @ SchemaError::Shape { .. } => invalid(shape.sentence()),
    })
}

/// The manifest as it is written, to be put back with one key changed.
fn read_manifest_object(archive: &mut Archive<'_>) -> ThemeFileResult<Map<String, Value>> {
    let bytes = manifest_bytes(archive)?;
    match serde_json::from_slice::<Value>(&bytes) {
        Ok(Value::Object(manifest)) => Ok(manifest),
        _ => Err(invalid(wording::MANIFEST_NOT_AN_OBJECT)),
    }
}

fn manifest_bytes(archive: &mut Archive<'_>) -> ThemeFileResult<Vec<u8>> {
    let bytes = read_entry(archive, MANIFEST_NAME, MAX_IMAGE_BYTES)?;
    Ok(json_text::without_byte_order_mark(&bytes).to_vec())
}

/// Only the image sizes: for a theme Edge installs itself (a store theme),
/// where the rest is Edge's own to judge but an image it cannot decode leaves
/// the theme uninstalled without a word.
pub(crate) fn check_image_sizes(zip_bytes: &[u8]) -> ThemeFileResult<()> {
    let mut archive = open(zip_bytes)?;
    let Some(theme) = read_manifest(&mut archive)?.theme else {
        return Ok(());
    };
    for path in theme.images.iter().flatten().map(|(_, path)| path) {
        let Ok(bytes) = read_entry(&mut archive, path, MAX_IMAGE_BYTES) else {
            continue;
        };
        check_size(&bytes, path)?;
    }
    Ok(())
}

fn check_size(bytes: &[u8], path: &str) -> ThemeFileResult<()> {
    if let Some((width, height)) = png_size(bytes) {
        let is_too_large = u64::from(width) * u64::from(height) > MAX_IMAGE_PIXELS;
        if is_too_large {
            return Err(invalid(wording::image_too_large(path)));
        }
    }
    Ok(())
}

fn check_image(archive: &mut Archive<'_>, key: &str, path: &str) -> ThemeFileResult<()> {
    let bytes = match read_entry(archive, path, MAX_IMAGE_BYTES) {
        Ok(bytes) => bytes,
        Err(ThemeFileError::Invalid(reason)) => {
            return Err(invalid(wording::image_unreadable(key, path, &reason)));
        }
        Err(error) => return Err(error),
    };
    let is_image = bytes.starts_with(PNG_MAGIC) || bytes.starts_with(JPEG_MAGIC);
    if !is_image {
        return Err(invalid(wording::image_not_png_or_jpeg(key, path)));
    }
    check_size(&bytes, path)
}

/// The size in a PNG's header chunk; None for a JPEG or a PNG too short to say.
fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let header = bytes
        .get(..PNG_HEADER_LENGTH)
        .filter(|_| bytes.starts_with(PNG_MAGIC))?;
    let read = |offset: usize| {
        header
            .get(offset..offset + size_of::<u32>())
            .and_then(|field| field.try_into().ok())
            .map(u32::from_be_bytes)
    };
    Some((read(PNG_WIDTH_OFFSET)?, read(PNG_HEIGHT_OFFSET)?))
}

#[cfg(test)]
pub(crate) mod tests;
