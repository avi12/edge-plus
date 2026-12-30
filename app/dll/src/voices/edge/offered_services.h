// offered_services.h — which services the user wants: the panel has a switch for
// each. It is read from the config file as a script or a text comes, never cached:
// an Edge with no window left gets no config apply, and must not go on sending text
// after one went off. UI thread only.
#pragma once
#include "core/shared/config.h"
#include "edge/resolve/availability.h"
#include "voices/edge/engine/service_set.h"
#include "voices/edge/reader/speech_token.h"

namespace edgeplus::voices {

// Set before unload: from then on every marked text is refused.
inline constinit bool g_isGoingAway = false;

// Whose switch is on. Claude's and ChatGPT's voices need all that Google's do,
// and more. Masked here, not only when the config is loaded: a feature may have
// stood down since.
[[nodiscard]] inline ServiceSet SwitchedOn(config::Wire wire) {
  const bool canList =
      availability::IsAvailable(edge155::signatures::Feature::kGoogleVoices) &&
      !ProcessToken().empty();
  if (!canList) {
    return {};
  }
  availability::Mask(&wire);
  return {.hasGoogle = wire.googleVoicesActive != 0,
          .hasClaude = wire.claudeVoicesActive != 0,
          .hasChatgpt = wire.chatgptVoicesActive != 0};
}

// As the config file says now.
[[nodiscard]] inline ServiceSet SwitchedOnNow() {
  config::Wire wire{};
  const bool isLoaded = config::LoadFromFile(&wire);
  return isLoaded ? SwitchedOn(wire) : ServiceSet{};
}

// Whose voices are listed and may get a text.
[[nodiscard]] inline ServiceSet Offered() {
  return g_isGoingAway ? ServiceSet{} : SwitchedOnNow();
}

}  // namespace edgeplus::voices
