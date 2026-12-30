// service_set.h — pure: which services' voices are offered. Each has a switch of
// its own in the panel.
#pragma once
#include <algorithm>
#include <iterator>
#include <optional>
#include <string>
#include <string_view>
#include <vector>
#include "find/text/web_text.h"
#include "voices/edge/engine/speech_engine.g.h"

namespace edgeplus::voices {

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

// The services that `isIncluded` says yes to.
template <class IsIncluded>
[[nodiscard]] constexpr ServiceSet ServicesThat(IsIncluded isIncluded) {
  return {.hasGoogle = isIncluded(Service::kGoogle),
          .hasClaude = isIncluded(Service::kClaude),
          .hasChatgpt = isIncluded(Service::kChatgpt)};
}

// Whether the service's voices speak through the user's sign-in.
[[nodiscard]] constexpr bool UsesAccount(Service service) {
  return std::ranges::find(kServicesWithAccount, service) !=
         kServicesWithAccount.end();
}

// The services whose voices do. The text of an InPrivate window goes to such a service only under the
// regular profile's account, and only after a pick made in that window.
inline constexpr ServiceSet kAccountServices = ServicesThat(UsesAccount);

// The site through whose page the service speaks; none for Google's speech, which
// carries its own key straight to the service. Google's site (SiteOf) is asked
// for its list of voices only, so that no text to read ever opens its page.
[[nodiscard]] constexpr std::optional<Site> SpeechSiteOf(Service service) {
  return UsesAccount(service) ? std::optional(SiteOf(service)) : std::nullopt;
}

// Each of `services`.
[[nodiscard]] inline std::vector<Service> ServicesOf(
    const ServiceSet& services) {
  std::vector<Service> listed;
  std::ranges::copy_if(kServices, std::back_inserter(listed),
                       [&services](Service service) {
                         return services.Contains(service);
                       });
  return listed;
}

// The service of this name (NameOf), as a script of ours tells it.
[[nodiscard]] constexpr std::optional<Service> ServiceNamed(
    std::string_view name) {
  const auto found = std::ranges::find(kServices, name, NameOf);
  return found == kServices.end() ? std::nullopt : std::optional(*found);
}

// The names of `services`, as a JavaScript array.
[[nodiscard]] inline std::string ServiceNamesLiteral(
    const ServiceSet& services) {
  std::string literal = "[";
  for (const Service service : ServicesOf(services)) {
    literal += web_text::JsStringLiteral(NameOf(service));
    literal += ", ";
  }
  literal += "]";
  return literal;
}

}  // namespace edgeplus::voices
