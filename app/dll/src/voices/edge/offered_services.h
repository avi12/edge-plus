// offered_services.h — what the user wants in Read Aloud: the panel has a
// switch for each service and for each list of the voice box that needs none.
// It is read from the config file as a script or a text comes, never cached: an
// Edge with no window left gets no config apply, and must not go on sending
// text after a service went off. UI thread only.
#pragma once
#include "core/shared/config.h"
#include "edge/resolve/availability.h"
#include "voices/edge/engine/service_set.h"
#include "voices/edge/reader/speech_token.h"

namespace edgeplus::voices {

// Set before unload: from then on every marked text is refused.
inline constinit bool g_isGoingAway = false;

struct ReadAloudChoice {
  // Whose voices are listed and may get a text.
  ServiceSet services;
  // The voice box has the "Audio output" list. Without it every voice is heard
  // from Windows' default device.
  bool hasOutputChoice = false;
  // Microsoft's voices are listed there by language.
  bool hasEdgesLanguages = false;

  bool operator==(const ReadAloudChoice&) const = default;

  [[nodiscard]] constexpr bool IsEmpty() const {
    return *this == ReadAloudChoice{};
  }

  // Whether the readers run our script: it lists the services' voices, and has
  // Microsoft's follow the language of the page.
  [[nodiscard]] constexpr bool HasReaderScript() const {
    return !services.IsEmpty() || hasEdgesLanguages;
  }

  // Whether the readers are to know the same of both.
  [[nodiscard]] constexpr bool IsSameInReaders(
      const ReadAloudChoice& other) const {
    return services == other.services &&
           hasEdgesLanguages == other.hasEdgesLanguages;
  }
};

// Whose switch is on. All of them need what Google's voices do: our scripts
// tell the DLL everything by a marked text. Masked here, not only when the
// config is loaded: a feature may have stood down since.
[[nodiscard]] inline ReadAloudChoice SwitchedOn(config::Wire wire) {
  using edge155::signatures::Feature;
  const bool canBeTold = availability::IsAvailable(Feature::kGoogleVoices) &&
                         !ProcessToken().empty();
  if (!canBeTold) {
    return {};
  }
  availability::Mask(&wire);
  // The list of outputs is in the box.
  const bool hasOutputChoice =
      wire.audioOutputActive != 0 &&
      availability::IsAvailable(Feature::kVoiceProviders);
  return {.services = {.hasGoogle = wire.googleVoicesActive != 0,
                       .hasClaude = wire.claudeVoicesActive != 0,
                       .hasChatgpt = wire.chatgptVoicesActive != 0},
          .hasOutputChoice = hasOutputChoice,
          .hasEdgesLanguages = wire.voicesByLanguageActive != 0};
}

// As the config file says now.
[[nodiscard]] inline ReadAloudChoice SwitchedOnNow() {
  config::Wire wire{};
  const bool isLoaded = config::LoadFromFile(&wire);
  return isLoaded ? SwitchedOn(wire) : ReadAloudChoice{};
}

// The same, until this DLL is about to go.
[[nodiscard]] inline ReadAloudChoice Wanted() {
  return g_isGoingAway ? ReadAloudChoice{} : SwitchedOnNow();
}

}  // namespace edgeplus::voices
