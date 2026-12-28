// edge_pages.h — the pages that script_runner.h works with, one per profile and
// site (claude.ai, chatgpt.com): a hidden page of our own, in no tab and no
// window, never opened for a moment in either. The user's tabs of those sites
// are never touched. UI thread only.
#pragma once
#include <windows.h>
#include <algorithm>
#include <optional>
#include <string_view>
#include <string>
#include <utility>
#include <vector>
#include "core/address.h"
#include "core/log.h"
#include "edge/api/page/hidden_contents.h"
#include "edge/api/page/navigation.h"
#include "edge/api/page/scripts.h"
#include "edge/api/page/web_contents.h"
#include "edge/api/tabs/tab_strip.h"
#include "edge/api/window/profile_kind.h"
#include "edge/api/window/browser.h"
#include "split/control/browser_windows.h"
#include "voices/edge/pages/page_source.h"
#include "voices/edge/engine/speech_engine.g.h"

namespace edgeplus::voices::service_pages {

// The profile whose sign-in the voices of `browserContext` use: the regular
// profile behind an InPrivate one, else its own. Never another regular profile's.
[[nodiscard]] inline void* AccountProfileOf(const void* browserContext) {
  void* regular = edge::RegularProfileBehind(browserContext);
  return regular ? regular : FromAddress<void*>(AddressOf(browserContext));
}

[[nodiscard]] inline ProfileId ProfileIdOf(const void* browserContext) {
  return ProfileId{AddressOf(AccountProfileOf(browserContext))};
}

// Calls `visit` with the account profile (AccountProfileOf) of each window that
// has a profile: an InPrivate window shows the regular profile behind it.
template <class Visit>
inline void ForEachShownBrowserContext(Visit visit) {
  control::ForEachBrowserWindow([&visit](HWND window) {
    void* tabStrip = edge::TsmForWindow(window);
    const void* browserContext =
        tabStrip ? edge::ProfileForTabStrip(tabStrip) : nullptr;
    if (browserContext) {
      visit(AccountProfileOf(browserContext));
    }
  });
}

// Calls `visit` with each profile that has a browser window.
template <class Visit>
inline void ForEachShownProfile(Visit visit) {
  ForEachShownBrowserContext([&visit](void* browserContext) {
    visit(ProfileIdOf(browserContext));
  });
}

class EdgePages {
 public:
  EdgePages() = default;
  // What is still open here could not be closed on the UI thread. Any other
  // thread that closes it takes Edge down, so it is left.
  ~EdgePages() {
    for (OpenPage& page : pages_) {
      [[maybe_unused]] const void* left = page.contents.release();
    }
  }
  EdgePages(const EdgePages&) = delete;
  EdgePages& operator=(const EdgePages&) = delete;
  EdgePages(EdgePages&&) = default;
  EdgePages& operator=(EdgePages&&) = delete;

  // Only for a profile that a browser window shows, its own or an InPrivate
  // one's: the id may name one that is gone.
  [[nodiscard]] bool Open(PageKey page) {
    void* browserContext = ShownProfile(page.profile);
    if (!browserContext) {
      LogPage("no window of the profile to read", page.site);
      return false;
    }
    Close(page);
    edge::OwnedContents contents = edge::CreateHiddenContents(browserContext);
    if (!contents) {
      LogPage("Edge gave no page for", page.site);
      return false;
    }
    const edge::OwnedGurl address(SitePageAddress(page.site));
    edge::NavigateTo(contents.get(), address.Get());
    pages_.push_back({.page = page, .contents = std::move(contents)});
    LogPage("opened a hidden page of", page.site);
    return true;
  }

  [[nodiscard]] PageCondition ConditionOf(PageKey page) const {
    void* contents = ContentsOf(page);
    if (!contents) {
      return PageCondition::kGone;
    }
    const bool hasArrived = !edge::TabUrl(contents).empty();
    if (!hasArrived) {
      return PageCondition::kLoading;
    }
    return edge::IsPageLive(contents) ? PageCondition::kLoaded
                                      : PageCondition::kGone;
  }

  void Run(PageKey page, const std::string& script,
           ScriptValueHandler handler) const {
    edge::RunScript(
        ContentsOf(page), script,
        [handler = std::move(handler)](const edge::ScriptResult& result) {
          handler(result.isString ? ScriptValue(result.text) : std::nullopt);
        });
  }

  void Close(PageKey page) {
    const auto found = std::ranges::find(pages_, page, &OpenPage::page);
    if (found == pages_.end()) {
      return;
    }
    // Forgotten first: closing it can call back into here.
    const edge::OwnedContents closed = std::move(found->contents);
    pages_.erase(found);
    LogPage("closes its page of", page.site);
  }

 private:
  // One line of the log about a site's page.
  static void LogPage(std::string_view what, Site site) {
    const std::string_view origin = SiteOrigin(site);
    Log("[pages] %.*s %.*s", static_cast<int>(what.size()), what.data(),
        static_cast<int>(origin.size()), origin.data());
  }

  struct OpenPage {
    PageKey page{};
    edge::OwnedContents contents;
  };

  [[nodiscard]] void* ContentsOf(PageKey page) const {
    const auto found = std::ranges::find(pages_, page, &OpenPage::page);
    return found == pages_.end() ? nullptr : found->contents.get();
  }

  // The profile's browser context, when a window shows it; else null.
  [[nodiscard]] static void* ShownProfile(ProfileId profile) {
    void* shown = nullptr;
    ForEachShownBrowserContext([&](void* browserContext) {
      if (ProfileIdOf(browserContext) == profile) {
        shown = browserContext;
      }
    });
    return shown;
  }

  std::vector<OpenPage> pages_;
};

}  // namespace edgeplus::voices::service_pages
