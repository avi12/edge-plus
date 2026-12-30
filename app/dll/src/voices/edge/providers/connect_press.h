// connect_press.h — answers the button of a voice box that connects a provider
// nobody is signed in to: its sign-in page, in a tab. Edge keeps the sign-in, and
// the voices are asked for as the box is shown next. UI thread only.
#pragma once
#include <optional>
#include <utility>
#include "edge/api/speech/utterance.h"
#include "edge/api/window/profile_kind.h"
#include "voices/edge/offered_services.h"
#include "voices/edge/voice_lists.h"
#include "voices/edge/engine/service_set.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/engine/voice_engine.h"
#include "voices/edge/providers/account_page.h"

namespace edgeplus::voices {

struct ConnectPress {
  Service service;
  // Of the box's window; only to be compared, for it may be gone.
  const void* browserContext;
};

inline constinit std::optional<ConnectPress> g_connectPress;

// A task for the engine's window: a tab in front closes the box whose own message
// told of the press.
inline void AnswerConnectPress() {
  const std::optional<ConnectPress> press =
      std::exchange(g_connectPress, std::nullopt);
  const bool canAnswer = press && !g_isGoingAway;
  if (canAnswer) {
    OpenAccountPage(press->browserContext,
                    SiteSignInAddress(SiteOf(press->service)));
  }
}

// The button was pressed: a marked preload with the name of the service.
inline void TakeConnectPress(const void* utterance) {
  const std::optional<Service> service =
      ServiceNamed(edge::UtteranceUtf8Text(utterance));
  const void* browserContext = edge::UtteranceBrowserContext(utterance);
  const bool canConnect = service && edge::IsRegularProfile(browserContext) &&
                          Wanted().services.Contains(*service);
  VoiceEngine* engine = canConnect ? EngineOrNew(nullptr) : nullptr;
  if (engine) {
    g_connectPress = {.service = *service, .browserContext = browserContext};
    engine->Post(&AnswerConnectPress);
  }
}

}  // namespace edgeplus::voices
