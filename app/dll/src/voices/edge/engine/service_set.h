// service_set.h — pure: which services' voices are offered. Each has a switch of
// its own in the panel.
#pragma once
#include <optional>
#include <string>
#include "find/text/web_text.h"
#include "voices/edge/engine/speech_engine.g.h"

namespace edgeplus::voices {

// Whether the service is asked which voices it has.
[[nodiscard]] constexpr bool IsAskedForVoices(Service service) {
  return !VoicesFileNameOf(service).empty();
}

struct ServiceSet {
  bool hasGoogle = false;
  bool hasClaude = false;
  bool hasChatgpt = false;

  bool operator==(const ServiceSet&) const = default;

  [[nodiscard]] constexpr bool IsEmpty() const {
    return !hasGoogle && !hasClaude && !hasChatgpt;
  }

  [[nodiscard]] constexpr bool Contains(Service service) const {
    switch (service) {
      case Service::kGoogle:
        return hasGoogle;
      case Service::kClaude:
        return hasClaude;
      case Service::kChatgpt:
        return hasChatgpt;
    }
    return false;
  }
};

// The services whose voices speak through the user's sign-in (the others need
// none). The text of an InPrivate window goes to such a service only under the
// regular profile's account, and only after a pick made in that window.
inline constexpr ServiceSet kAccountServices = {
    .hasGoogle = false, .hasClaude = true, .hasChatgpt = true};

[[nodiscard]] constexpr bool UsesAccount(Service service) {
  return kAccountServices.Contains(service);
}

// The site through whose page the service speaks; none for Google's speech, which
// carries its own key straight to the service. Google's site (SiteOf) is asked
// for its list of voices only, so that no text to read ever opens its page.
[[nodiscard]] constexpr std::optional<Site> SpeechSiteOf(Service service) {
  return UsesAccount(service) ? std::optional(SiteOf(service)) : std::nullopt;
}

// The names of `services`, as a JavaScript array.
[[nodiscard]] inline std::string ServiceNamesLiteral(
    const ServiceSet& services) {
  std::string literal = "[";
  for (const Service service : kServices) {
    if (services.Contains(service)) {
      literal += web_text::JsStringLiteral(NameOf(service));
      literal += ", ";
    }
  }
  literal += "]";
  return literal;
}

}  // namespace edgeplus::voices
