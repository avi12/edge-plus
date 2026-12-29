// offered_services.h — which services the user wants: the panel has a switch for
// each, and the voice box can disconnect the account of one that speaks through
// the user's sign-in. Both are read from their files as a script or a text comes,
// never cached: an Edge with no window left gets no config apply, and must not go
// on sending text after one went off. UI thread only.
#pragma once
#include <string>
#include "core/shared/config.h"
#include "edge/resolve/availability.h"
#include "voices/edge/engine/service_set.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/engine/voices_folder.h"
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

// Whose voices this Edge can list, whatever is switched on.
[[nodiscard]] inline ServiceSet Listable() {
  config::Wire wire{};
  wire.googleVoicesActive = 1;
  wire.claudeVoicesActive = 1;
  wire.chatgptVoicesActive = 1;
  return SwitchedOn(wire);
}

// As the config file says now.
[[nodiscard]] inline ServiceSet SwitchedOnNow() {
  config::Wire wire{};
  const bool isLoaded = config::LoadFromFile(&wire);
  return isLoaded ? SwitchedOn(wire) : ServiceSet{};
}

// Whether the user's sign-in may be used for the service.
[[nodiscard]] inline bool IsAccountConnected(Service service) {
  const std::wstring folder = VoicesFolderPath();
  return split_is_account_connected(folder.data(), folder.size(), service);
}

// Keeps that. Whether it is kept.
inline bool SetAccountConnected(Service service, bool isConnected) {
  const std::wstring folder = VoicesFolderPath();
  return split_set_account_connected(folder.data(), folder.size(), service,
                                     isConnected);
}

// Those of `services` that may be asked: all but the ones whose account is
// disconnected.
[[nodiscard]] inline ServiceSet ConnectedOf(const ServiceSet& services) {
  const auto canAsk = [&services](Service service) {
    return services.Contains(service) && IsAccountConnected(service);
  };
  return {.hasGoogle = canAsk(Service::kGoogle),
          .hasClaude = canAsk(Service::kClaude),
          .hasChatgpt = canAsk(Service::kChatgpt)};
}

// Who is in the "Provider" list.
[[nodiscard]] inline ServiceSet Listed() {
  return g_isGoingAway ? ServiceSet{} : SwitchedOnNow();
}

// Whose voices are listed and may get a text.
[[nodiscard]] inline ServiceSet Offered() {
  return ConnectedOf(Listed());
}

}  // namespace edgeplus::voices
