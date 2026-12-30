//! A `claude.ai` that nobody asks for real.

use std::sync::LazyLock;

use serde_json::{Value, json};

use crate::service_network::exchange::NetworkEvent;
use crate::service_network::secrets::SecretBytes;
use crate::service_network::testing::fake_edge::{Connection, FakeService, Line, Received};

pub(super) const PACKET_COUNT: usize = 60;
pub(super) const SOUND_PACKET: [u8; 4] = [0x78, 1, 2, 3];
const ORGANIZATIONS: &str = r#"[{"uuid":"api","capabilities":["api"]},
    {"uuid":"chats","capabilities":["chat","claude_max"]}]"#;
const SEVERAL_THAT_CHAT: &str = r#"[{"uuid":"api","capabilities":["api"]},
    {"uuid":"chats","capabilities":["chat"]},{"uuid":"employer","capabilities":["chat"]}]"#;
const ABNORMAL: i32 = 1006;
const NORMAL: i32 = 1000;

/// What the site hands its app as it starts, the account with it.
static START: LazyLock<String> = LazyLock::new(|| {
    let spanish = json!({
        "code": "es-419",
        "display_name": "Espa\u{f1}ol",
        "voices": [
            {
                "id": "es-luz",
                "display_name": "Luz",
                "gender": "female",
                "preview_url": "https://made.up/luz",
            },
            { "display_name": "without an id" },
        ],
    });
    let english = json!({
        "code": "en",
        "display_name": "English",
        "voices": [{ "id": "plain", "display_name": "Plain" }],
    });
    let listing = json!({ "speech_input": { "supported_languages": [english, spanish] } });
    start_with(&json!({
        "defaultValue": null,
        "rules": [{ "id": "a" }, { "force": listing }],
    }))
});

fn start_with(voices_setting: &Value) -> String {
    json!({
        "account": { "email_address": "made@up" },
        "growthbook": { "features": { "1": { "defaultValue": "not the organization's" } } },
        "org_growthbook": { "features": {
            "1": { "defaultValue": "another setting" },
            "3144359428": voices_setting,
        } },
    })
    .to_string()
}

/// What the made-up service does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Scenario {
    Speaks,
    SignedOut,
    Challenged,
    NoPlan,
    SeveralOrganizations { used_last: &'static str },
    Offline,
    NeverAnswers,
    NeverOpens,
    RefusesSocket,
    UnknownBackend,
    Limit,
    BreaksOff,
    Silent,
    CompletesWithoutSound,
    NoVoices,
    StartRefused,
}

impl Scenario {
    fn organizations(self) -> &'static str {
        match self {
            Self::NoPlan => r#"[{"uuid":"api","capabilities":["api"]}]"#,
            Self::SeveralOrganizations { .. } => SEVERAL_THAT_CHAT,
            _ => ORGANIZATIONS,
        }
    }
}

impl FakeService for Scenario {
    fn answer(&self, request: &Received, line: &Line) {
        let is_start = request.path.starts_with("/edge-api/bootstrap/");
        match self {
            Self::SignedOut => line.answer(403, "", r#"{"type":"error"}"#),
            Self::Challenged => line.answer(403, "CF-Mitigated: challenge\r\n", ""),
            Self::Offline => line.break_off(),
            Self::NeverAnswers => {}
            Self::NoVoices if is_start => line.answer(200, "", &start_with(&Value::Null)),
            Self::StartRefused if is_start => line.answer(500, "", ""),
            _ if is_start => line.answer(200, "", &START),
            _ => line.answer(200, "", self.organizations()),
        }
    }

    fn connect(&self, connection: &Connection, line: &Line) {
        match self {
            Self::NeverOpens => {}
            Self::RefusesSocket => line.close(ABNORMAL),
            Self::UnknownBackend if connection.query.contains_key("speech_backend") => {
                line.tell(NetworkEvent::Opened);
                line.close(4421);
            }
            _ => line.tell(NetworkEvent::Opened),
        }
    }

    fn hear(&self, connection: &Connection, line: &Line) {
        let is_all_said = connection
            .sent
            .last()
            .is_some_and(|message| message["type"] == "close_stream");
        if !is_all_said {
            return;
        }
        let packet = || line.tell(NetworkEvent::Binary(SecretBytes::new(SOUND_PACKET.into())));
        let text = |message: Value| line.tell(NetworkEvent::Text(message.to_string().into()));
        match self {
            Self::Silent => {}
            Self::CompletesWithoutSound => {
                text(json!({ "type": "SpeechComplete", "audio_sent_ms": 0 }));
            }
            Self::Limit => {
                text(json!({ "type": "SpeechError", "error_code": "limit", "limit": 1 }));
            }
            Self::BreaksOff => {
                packet();
                line.close(ABNORMAL);
            }
            _ => {
                line.tell(NetworkEvent::Text("not JSON".to_owned().into()));
                text(json!({ "type": "SomethingNew", "of": "ours" }));
                for _ in 0..PACKET_COUNT {
                    packet();
                }
                text(json!({ "type": "SpeechComplete", "audio_sent_ms": 1200 }));
                line.close(NORMAL);
            }
        }
    }

    fn last_organization(&self) -> &'static str {
        match self {
            Self::SeveralOrganizations { used_last } => used_last,
            _ => panic!("the cookie is read only when it is needed"),
        }
    }
}
