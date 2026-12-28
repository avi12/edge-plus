use crate::themes::package::manifest;
use crate::themes::package::theme_manifest::*;

#[test]
fn a_message_token_is_its_message_and_any_other_text_itself() {
    let messages = serde_json::json!({ "APPNAME": { "message": "Sunset" } });
    assert_eq!(Some("Plain"), localized("Plain", None));
    assert_eq!(
        Some("Sunset"),
        localized("__MSG_appName__", Some(&messages)),
        "the key matches whatever its case"
    );
    assert_eq!(None, localized("__MSG_gone__", Some(&messages)));
    assert_eq!(None, localized("__MSG_appName__", None));
}

/// A ZIP of `entries`, each a name and its bytes.
pub(crate) fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in entries {
        writer
            .start_file(*name, SimpleFileOptions::default())
            .expect("start");
        writer.write_all(bytes).expect("write");
    }
    writer.finish().expect("finish").into_inner()
}

fn png_of(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes
}

const UHD_WIDTH: u32 = 3840;
const UHD_HEIGHT: u32 = 2160;

#[test]
fn a_theme_image_past_four_megapixels_is_refused() {
    let manifest = r#"{"manifest_version":3,"name":"T","version":"1.0.0","theme":{"images":{"theme_ntp_background":"ntp.png"}}}"#;
    let check = |image: &[u8]| {
        validate(&zip_of(&[
            (MANIFEST_NAME, manifest.as_bytes()),
            ("ntp.png", image),
        ]))
    };
    assert!(check(&png_of(2560, 1440)).is_ok(), "2560x1440 installs");
    let refused = check(&png_of(UHD_WIDTH, UHD_HEIGHT));
    assert!(
        matches!(refused, Err(ThemeFileError::Invalid(message)) if message == "Could not decode image: 'ntp.png'"),
        "4K is refused in Edge's own words"
    );
}

#[test]
fn only_the_image_sizes_are_checked_for_a_store_theme() {
    let manifest = r#"{"theme":{"images":{"theme_ntp_background":"ntp.png"}}}"#;
    let check = |image: &[u8]| {
        check_image_sizes(&zip_of(&[
            (MANIFEST_NAME, manifest.as_bytes()),
            ("ntp.png", image),
        ]))
    };
    assert!(
        check(&png_of(1920, 1080)).is_ok(),
        "no name or version needed"
    );
    assert!(check(&png_of(3840, 2160)).is_err(), "4K is refused");
}

fn refusal(manifest: &str) -> Option<String> {
    match validate(&zip_of(&[(MANIFEST_NAME, manifest.as_bytes())])) {
        Err(ThemeFileError::Invalid(message)) => Some(message),
        _ => None,
    }
}

#[test]
fn broken_themes_are_refused_with_a_reason() {
    let cases = [
        (
            r#"{"name":"t","manifest_version":3,"version":"1","theme":{"images":{"x":"gone.png"}}}"#,
            "image x (gone.png): gone.png is missing",
        ),
        (
            r#"{"name":"t","manifest_version":3,"version":"1","theme":{"images":{"x":"manifest.json"}}}"#,
            "image x (manifest.json) is not a PNG or JPEG",
        ),
        (
            r#"{"name":"t","manifest_version":3,"version":"1","theme":{"colors":{"frame":[300,0,0]}}}"#,
            "theme.colors.frame: has a value out of range",
        ),
        (
            r#"{"name":"t","manifest_version":3,"version":"1","theme":{"colors":{"frame":[1.5,0,0]}}}"#,
            "theme.colors.frame: has a value out of range",
        ),
        (
            r#"{"name":"t","manifest_version":3,"version":"1","theme":{"colors":{"frame":[0,0]}}}"#,
            "theme.colors.frame: needs 3 or 4 numbers",
        ),
        (
            r#"{"name":"t","manifest_version":3,"version":"1","theme":{"tints":{"b":[2,0,0]}}}"#,
            "theme.tints.b: has a value out of range",
        ),
        (
            r#"{"name":"t","manifest_version":3,"version":"1"}"#,
            "manifest.json has no \"theme\" section",
        ),
        (
            r#"{"name":"t","manifest_version":3,"version":"1.x","theme":{}}"#,
            "version: \"1.x\" is not a valid version",
        ),
        (
            r#"{"manifest_version":3,"version":"1","theme":{}}"#,
            "manifest.json has no name",
        ),
        (
            r#"{"name":"t","version":"1","theme":{}}"#,
            "manifest.json has no manifest_version",
        ),
        (
            r#"{"name":"t","manifest_version":1,"version":"1","theme":{}}"#,
            "manifest_version: must be 2 or 3",
        ),
        // Said plainly, with its line, not as the parser's message.
        (
            "{\n  \"name\": oops }",
            "manifest.json is not valid JSON (line 2)",
        ),
    ];
    for (manifest, reason) in cases {
        assert_eq!(Some(reason.to_owned()), refusal(manifest), "{manifest}");
    }
}

#[test]
fn a_good_theme_passes_and_versions_are_digits_only() {
    let manifest = br#"{"name":"t","manifest_version":3,"version":"1","theme":{"colors":{"frame":[1,2,3,0.5]},"tints":{"buttons":[-1,0.5,1]}}}"#;
    assert!(validate(&zip_of(&[(MANIFEST_NAME, manifest)])).is_ok());
    assert_eq!(Some(12), manifest::digits("12"));
    assert_eq!(None, manifest::digits("+1"));
    assert_eq!(None, manifest::digits(""));
    assert_eq!(None, manifest::digits("70000"));
    assert_eq!(
        Some("version: \"1.2.3.4.5\" is not a valid version".to_owned()),
        refusal(r#"{"name":"t","manifest_version":3,"version":"1.2.3.4.5","theme":{}}"#)
    );
}

const REVISION: u16 = 7;

#[test]
fn revise_stamps_the_revision_after_three_parts() {
    let zip = zip_of(&[
        (
            MANIFEST_NAME,
            br#"{"name":"z","manifest_version":3,"version":"2","theme":{}}"#,
        ),
        ("images/a.png", b"png"),
    ]);
    let (revised, version) = revise(&zip, REVISION).expect("revise");
    assert_eq!("2.0.0.7", version);
    let mut archive = ZipArchive::new(Cursor::new(revised.as_slice())).expect("zip");
    assert!(archive.by_name("images/a.png").is_ok());
    let mut text = String::new();
    archive
        .by_name(MANIFEST_NAME)
        .expect("manifest")
        .read_to_string(&mut text)
        .expect("read");
    assert!(text.contains("\"2.0.0.7\""));
}
