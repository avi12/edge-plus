//! The asking for who is signed in, against made-up services.

use serde_json::json;

use super::*;
use crate::service_network::boundary::Cookies;
use crate::service_network::testing::fake_edge::{
    FakeNetwork, FakeService, Line, PICTURE_ORIGIN, Received, TOKEN_MARK,
};
use crate::stop::StopSource;

const PICTURE_PATH: &str = "/ada.gif";
const PICTURE: &str = "GIF89a";

/// Every service, which answer alike.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Site {
    KnowsAda,
    KnowsNoPicture,
    NamesNobody,
    SignedOut,
    Challenged,
    HasPageForPicture,
}

impl FakeService for Site {
    fn answer(&self, request: &Received, line: &Line) {
        if self == &Self::Challenged {
            line.answer(403, "cf-mitigated: challenge\r\n", "");
            return;
        }
        let answer = match (self, request.path.as_str()) {
            (Self::SignedOut, _) => return line.answer(401, "", ""),
            (_, "/api/auth/session") => {
                json!({ "accessToken": format!("{TOKEN_MARK}1"), "user": { "name": "Eve" } })
            }
            (_, "/app") => {
                let button = r#"<a aria-label="Account: Ada (ada@made.up)">"#;
                let values = json!({ "SNlM0e": format!("{TOKEN_MARK}1") });
                return line.answer(200, "", &format!("{values}{button}"));
            }
            (Self::HasPageForPicture, PICTURE_PATH) => json!("no picture"),
            (_, PICTURE_PATH) => return line.answer(200, "", PICTURE),
            (Self::NamesNobody, _) => json!({ "email": 7, "full_name": " ", "id": "a" }),
            (_, "/api/account") => {
                json!({ "email_address": "ada@made.up", "full_name": null, "display_name": "Ada" })
            }
            (Self::KnowsNoPicture, _) => json!({ "name": "Ada", "picture": "http://made.up/a" }),
            (_, "/backend-api/me") => json!({
                "email": "ada@made.up",
                "name": "Ada",
                "picture": format!("{PICTURE_ORIGIN}{PICTURE_PATH}"),
            }),
            (_, path) => panic!("nobody asks for {path}"),
        };
        line.answer(200, "", &answer.to_string());
    }
}

fn ask(network: &FakeNetwork, service: Service) -> Result<Option<AccountIdentity>, ServiceFailure> {
    fetch_identity(service, &network.profile(), &StopSource::new().token())
}

fn ada_with(picture: Option<&str>) -> AccountIdentity {
    let owned = |text: &str| Some(text.to_owned());
    AccountIdentity::new(
        owned("Ada"),
        owned("ada@made.up"),
        picture.map(str::to_owned),
    )
    .unwrap()
}

#[test]
fn each_service_says_who_is_signed_in() {
    let network = FakeNetwork::of(Site::KnowsAda);
    assert_eq!(ask(&network, Service::Claude), Ok(Some(ada_with(None))));
    let address = format!("{PICTURE_ORIGIN}{PICTURE_PATH}");
    let ada = ada_with(Some(&address));
    assert_eq!(ask(&network, Service::Chatgpt), Ok(Some(ada)));
    let [user] = network.received_at("/me").try_into().unwrap();
    assert_eq!(user.token(), Some(1));
    // It is asked anew, for it may be somebody else by now.
    assert!(ask(&network, Service::Chatgpt).is_ok());
    assert_eq!(network.received_at("/session").len(), 2);
    let ada = ada_with(None);
    assert_eq!(ask(&network, Service::Google), Ok(Some(ada)));
    assert!(network.is_idle());
}

#[test]
fn nobody_is_made_up() {
    for service in [Service::Claude, Service::Chatgpt] {
        for (site, expected) in [
            (Site::NamesNobody, Ok(None)),
            (Site::SignedOut, Err(ServiceFailure::NotSignedIn)),
            (Site::Challenged, Err(ServiceFailure::Challenged)),
        ] {
            let network = FakeNetwork::of(site);
            assert_eq!(ask(&network, service), expected, "{service:?} {site:?}");
        }
    }
}

#[test]
fn a_picture_is_fetched_as_nobody() {
    let stop = StopSource::new().token();
    let picture_from = |site| {
        let network = FakeNetwork::of(site);
        let ada = ask(&network, Service::Chatgpt).unwrap().unwrap();
        let picture = fetch_picture(Service::Chatgpt, &ada, &network.profile(), &stop);
        (picture, network.received_at(PICTURE_PATH))
    };
    let (picture, received) = picture_from(Site::KnowsAda);
    let picture = picture.unwrap().unwrap();
    assert_eq!(picture.as_str(), "data:image/gif;base64,R0lGODlh");
    let [request] = received.try_into().unwrap();
    assert_eq!((request.cookies, request.token()), (Cookies::None, None));
    let (picture, _) = picture_from(Site::HasPageForPicture);
    assert_eq!(picture, Err(ServiceFailure::Unreadable));
    let (picture, received) = picture_from(Site::KnowsNoPicture);
    assert_eq!((picture, received.len()), (Ok(None), 0));
}

#[test]
fn nothing_of_the_user_is_printed() {
    let printed = format!("{:?}", ada_with(Some("https://made.up/ada")));
    assert_eq!(printed, "AccountIdentity { .. }");
}
