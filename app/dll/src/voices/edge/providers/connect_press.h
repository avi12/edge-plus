// connect_press.h — answers the button of a voice box that connects a provider
// nobody is signed in to: its sign-in page, in a tab. Edge keeps the sign-in, and
// the voices are asked for as the box is shown next. UI thread only.
#pragma once
#include <optional>
#include <string_view>
#include "edge/api/speech/utterance.h"
#include "edge/api/window/profile_kind.h"
#include "voices/edge/offered_services.h"
#include "voices/edge/voice_lists.h"
#include "voices/edge/engine/service_set.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/engine/voice_engine.h"
#include "voices/edge/sign_in/account_page.h"

namespace edgeplus::voices {

// The button was pressed: a marked preload with the name of the service. The page
// is opened later, for a tab in front closes the box whose own message this is.
inline void TakeConnectPress(const void* utterance) {
  const std::optional<Service> service =
      ServiceNamed(edge::UtteranceUtf8Text(utterance));
  const void* browserContext = edge::UtteranceBrowserContext(utterance);
  const bool canConnect = service && edge::IsRegularProfile(browserContext) &&
                          Wanted().services.Contains(*service);
  VoiceEngine* engine = canConnect ? EngineOrNew(nullptr) : nullptr;
  if (engine) {
    const std::string_view address = SiteSignInAddress(SiteOf(*service));
    engine->Post([browserContext, address] {
      OpenAccountPage(browserContext, address);
    });
  }
}

}  // namespace edgeplus::voices
