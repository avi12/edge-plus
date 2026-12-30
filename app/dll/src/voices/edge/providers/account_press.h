// account_press.h — answers the buttons of a voice box that connect a provider
// nobody is signed in to, and that switch the account of one: its page for that,
// in a tab. Edge keeps the sign-in, and the account and its voices are asked for
// as the box is shown next. UI thread only.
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

// A button was pressed: a marked preload with the name of the service. The page
// at `addressAt` its site is opened later, for a tab in front closes the box whose own message this is.
inline void TakeAccountPress(const void* utterance,
                             std::string_view (*addressAt)(Site site)) {
  const std::optional<Service> service =
      ServiceNamed(edge::UtteranceUtf8Text(utterance));
  const void* browserContext = edge::UtteranceBrowserContext(utterance);
  const bool canOpen = service && edge::IsRegularProfile(browserContext) &&
                       Wanted().services.Contains(*service);
  VoiceEngine* engine = canOpen ? EngineOrNew(nullptr) : nullptr;
  if (engine) {
    const std::string_view address = addressAt(SiteOf(*service));
    engine->Post([browserContext, address] {
      OpenAccountPage(browserContext, address);
    });
  }
}

}  // namespace edgeplus::voices
