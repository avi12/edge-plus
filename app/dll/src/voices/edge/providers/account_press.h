// account_press.h — answers the buttons for an account in a voice box: signing in,
// switching, connecting and disconnecting. UI thread only.
#pragma once
#include <optional>
#include <string_view>
#include <utility>
#include "core/log.h"
#include "edge/api/speech/utterance.h"
#include "edge/api/window/profile_kind.h"
#include "voices/edge/offered_services.h"
#include "voices/edge/script_note.h"
#include "voices/edge/voice_lists.h"
#include "voices/edge/wanted_services.h"
#include "voices/edge/engine/service_set.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/engine/voice_engine.h"
#include "voices/edge/providers/account_page.h"

namespace edgeplus::voices {

// A button for an account that was pressed in a voice box.
struct AccountPress {
  ScriptNote button;
  Service service;
  // Of the box's window; only to be compared, for it may be gone.
  const void* browserContext;
};

inline constinit std::optional<AccountPress> g_accountPress;

// The service is about to have another user in that profile: it is asked for its
// voices again once a reader or a voice box is opened next.
inline void OpenPageOf(const AccountPress& press, std::string_view address) {
  g_engine->ForgetAccount(press.service,
                          service_pages::ProfileIdOf(press.browserContext));
  OpenAccountPage(press.browserContext, address);
}

inline void ConnectAccount(Service service, bool isConnected) {
  if (!SetAccountConnected(service, isConnected)) {
    Log("[voices] whether an account is connected couldn't be kept");
  }
  ApplyServices(Listed());
}

// A task for the engine's window: a tab in front closes the box whose own message
// told of the press.
inline void AnswerAccountPress() {
  const std::optional<AccountPress> press =
      std::exchange(g_accountPress, std::nullopt);
  const bool canAnswer = press && g_engine != nullptr && !g_isGoingAway;
  if (!canAnswer) {
    return;
  }
  const Site site = SiteOf(press->service);
  switch (press->button) {
    case ScriptNote::kSignIn:
      OpenPageOf(*press, SiteSignInAddress(site));
      break;
    case ScriptNote::kSwitchAccount:
      OpenPageOf(*press, SiteOrigin(site));
      break;
    case ScriptNote::kConnect:
      ConnectAccount(press->service, true);
      break;
    case ScriptNote::kDisconnect:
      ConnectAccount(press->service, false);
      break;
    default:
      break;
  }
}

inline void TakeAccountPress(ScriptNote button, const void* utterance) {
  const std::optional<Service> service =
      ServiceNamed(edge::UtteranceUtf8Text(utterance));
  const void* browserContext = edge::UtteranceBrowserContext(utterance);
  const bool canChange = service && edge::IsRegularProfile(browserContext) &&
                         Listed().Contains(*service);
  VoiceEngine* engine = canChange ? EngineOrNew(nullptr) : nullptr;
  if (engine) {
    g_accountPress = {.button = button,
                      .service = *service,
                      .browserContext = browserContext};
    engine->Post(&AnswerAccountPress);
  }
}

}  // namespace edgeplus::voices
