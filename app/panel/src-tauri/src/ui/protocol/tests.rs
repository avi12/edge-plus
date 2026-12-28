use crate::ui::protocol::*;
use std::fmt::Write;
use std::path::Path;

fn message_types(constant: &str, table: &[(&str, &str)]) -> String {
    let mut text = format!("export const {constant} = {{\n");
    for (name, _) in table {
        let _ = writeln!(text, "  {name}: \"{name}\",");
    }
    text.push_str("} as const;\n\n");
    text
}

/// Writes ui/protocol.g.ts from the types above; tools\lint.ps1 fails a
/// committed copy that disagrees.
#[test]
fn export_the_window_types() {
    let mut generated = String::from(
        "// Generated from src-tauri/src/ui/protocol.rs by its export test (cargo test).\n\
         // Do not edit: change protocol.rs and run the test again.\n\n\
         import type { ProtocolWithReturn } from \"winui-svelte/messaging\";\n\n",
    );
    for declaration in [
        Feature::decl(),
        ThemeBadge::decl(),
        ThemeRow::decl(),
        ThemeOption::decl(),
        ThemingView::decl(),
        OwnCard::decl(),
        SwitchKey::decl(),
        EdgeBuild::decl(),
        CardHold::decl(),
        CardView::decl(),
        InjectOffer::decl(),
        UpdateView::decl(),
        FooterView::decl(),
        View::decl(),
        ColorMode::decl(),
        Action::decl(),
        Bounds::decl(),
    ] {
        let _ = writeln!(generated, "export {declaration}\n");
    }
    generated.push_str(&message_types("CoreMessageType", &CORE_MESSAGE_TYPES));
    generated.push_str(&message_types("UiMessageType", &UI_MESSAGE_TYPES));
    generated.push_str(&message_types("TrayMessageType", &TRAY_MESSAGE_TYPES));
    generated.push_str("export interface EdgePlusProtocolMap {\n");
    for (constant, table) in [
        ("CoreMessageType", CORE_MESSAGE_TYPES.as_slice()),
        ("UiMessageType", UI_MESSAGE_TYPES.as_slice()),
        ("TrayMessageType", TRAY_MESSAGE_TYPES.as_slice()),
    ] {
        for (name, data) in table {
            let _ = writeln!(
                generated,
                "  [{constant}.{name}]: ProtocolWithReturn<{data}, void>;"
            );
        }
    }
    generated.push_str("}\n");
    let target = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("ui")
        .join("protocol.g.ts");
    let current = std::fs::read_to_string(&target).unwrap_or_default();
    let is_stale = current != generated;
    if is_stale {
        std::fs::write(&target, generated).expect("write ui/protocol.g.ts");
    }
}

#[test]
fn the_type_tables_list_every_message() {
    for (declaration, table) in [
        (CoreMessage::decl(), CORE_MESSAGE_TYPES.as_slice()),
        (UiMessage::decl(), UI_MESSAGE_TYPES.as_slice()),
        (TrayMessage::decl(), TRAY_MESSAGE_TYPES.as_slice()),
    ] {
        assert_eq!(declaration.matches("\"type\":").count(), table.len());
        for (name, _) in table {
            assert!(declaration.contains(&format!("\"type\": \"{name}\"")));
        }
    }
}

const FIRST_FRAME_ID: u32 = 3;
const SECOND_FRAME_ID: u32 = 4;
const TIMESTAMP: u64 = 9;
const WIDTH: i32 = 3;
const HEIGHT: i32 = 4;

#[test]
fn a_core_request_serialises_with_type_and_data() {
    let frame = RequestFrame {
        id: FIRST_FRAME_ID,
        message: CoreMessage::Notice("hi".to_owned()),
        timestamp: TIMESTAMP,
    };
    assert_eq!(
        serde_json::to_string(&frame).expect("a valid frame"),
        r#"{"id":3,"type":"notice","data":"hi","timestamp":9}"#
    );
    let frame = RequestFrame {
        id: SECOND_FRAME_ID,
        message: CoreMessage::BringBack,
        timestamp: TIMESTAMP,
    };
    assert_eq!(
        serde_json::to_string(&frame).expect("a valid frame"),
        r#"{"id":4,"type":"bringBack","timestamp":9}"#
    );
    let place = CoreMessage::Place(Bounds {
        x: 1,
        y: 2,
        width: WIDTH,
        height: HEIGHT,
    });
    assert_eq!(
        serde_json::to_string(&place).expect("a valid frame"),
        r#"{"type":"place","data":{"x":1,"y":2,"width":3,"height":4}}"#
    );
}

#[test]
fn a_window_request_parses() {
    let line = r#"{"id":7,"type":"action","data":{"kind":"inject"},"timestamp":5}"#;
    assert_eq!(
        parse_incoming(line).expect("a valid frame"),
        Incoming::Request(RequestFrame {
            id: 7,
            message: UiMessage::Action(Action::Inject),
            timestamp: 5,
        })
    );
    for line in [
        r#"{"id":1,"type":"refresh","data":null,"timestamp":5}"#,
        r#"{"id":1,"type":"refresh"}"#,
    ] {
        assert!(matches!(
            parse_incoming(line).expect("a valid frame"),
            Incoming::Request(RequestFrame {
                message: UiMessage::Refresh,
                ..
            })
        ));
    }
    let line = r#"{"id":2,"type":"bounds","data":{"x":1,"y":2,"width":3,"height":4}}"#;
    assert!(matches!(
        parse_incoming(line).expect("a valid frame"),
        Incoming::Request(RequestFrame {
            message: UiMessage::Bounds(_),
            ..
        })
    ));
}

fn set_switch(key: &str) -> serde_json::Result<Action> {
    serde_json::from_str(&format!(
        r#"{{"kind":"setSwitch","key":"{key}","isOn":true}}"#
    ))
}

#[test]
fn a_switch_is_named_by_its_feature_or_own_card() {
    for (name, key) in [
        ("cyberpunkSkin", SwitchKey::Feature(Feature::CyberpunkSkin)),
        ("autoInject", SwitchKey::Own(OwnCard::AutoInject)),
    ] {
        assert_eq!(
            set_switch(name).expect("a known switch"),
            Action::SetSwitch { key, is_on: true }
        );
    }
    assert!(set_switch("tabSpine").is_err(), "an unknown switch");
}

#[test]
fn a_response_is_recognised_and_tolerated() {
    assert_eq!(
        parse_incoming(r#"{"id":2,"response":null}"#).expect("a valid frame"),
        Incoming::Response
    );
    assert_eq!(
        parse_incoming(r#"{"id":2,"error":"no"}"#).expect("a valid frame"),
        Incoming::Response
    );
    assert!(parse_incoming("not json").is_err());
}

#[test]
fn an_action_is_answered_with_and_without_an_error() {
    assert_eq!(
        serde_json::to_string(&ResponseFrame::of(7, None)).expect("a valid frame"),
        r#"{"id":7,"response":null}"#
    );
    assert_eq!(
        serde_json::to_string(&ResponseFrame::of(7, Some("nope".to_owned())))
            .expect("a valid frame"),
        r#"{"id":7,"error":"nope"}"#
    );
}
