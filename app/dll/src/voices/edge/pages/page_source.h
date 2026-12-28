// page_source.h — pure: what script_runner.h needs of Edge: a page of a
// service's site per profile and site, opened and closed on demand, and scripts
// run in it. Edge's side of it is edge_pages.h; the test has a stand-in.
#pragma once
#include <concepts>
#include <cstdint>
#include <functional>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include "voices/edge/engine/speech_engine.g.h"

namespace edgeplus::voices::service_pages {

// Which page: one for each site and profile. Edge adds the user's session to
// what a page sends, and Edge+ never sees it. What a site's page is from, and
// which of its files is opened (a small text file, not its app: signed out, the
// app shows a sign-in page that is so busy that a script waits there for up to 90
// seconds, while the text file is answered at once and nothing of the site runs)
// is written once, in Rust (SiteOrigin and SitePageAddress).
struct PageKey {
  Site site = Site::kNone;
  ProfileId profile{};

  auto operator<=>(const PageKey&) const = default;
};

enum class PageCondition : uint8_t {
  // Not open, or its renderer ended.
  kGone,
  kLoading,
  kLoaded
};

// The value of a script; nullopt when it was not a string.
using ScriptValue = std::optional<std::string>;
using ScriptValueHandler = std::function<void(const ScriptValue&)>;

template <class Candidate>
concept PageSource =
    requires(Candidate& pages, PageKey page, const std::string& script,
             ScriptValueHandler handler) {
      // Whether the profile has its page of the site now.
      { pages.Open(page) } -> std::same_as<bool>;
      { pages.ConditionOf(page) } -> std::same_as<PageCondition>;
      // The handler is called later, or never when the page goes away.
      { pages.Run(page, script, std::move(handler)) } -> std::same_as<void>;
      // Never called from inside a script's handler, which its page still runs.
      { pages.Close(page) } -> std::same_as<void>;
    };

}  // namespace edgeplus::voices::service_pages
