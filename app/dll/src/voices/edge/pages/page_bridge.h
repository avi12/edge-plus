// page_bridge.h — runs the scripts Rust asks for in a page of a service's site
// (claude.ai, chatgpt.com), on Edge's UI thread, and hands back what they say.
// It knows nothing of what is in them. Any thread asks; a message-only window
// and its one timer do the rest. The timer runs only while a script or a page is
// awaited, or one of our pages is open.
//
// The order at the end: Close on the UI thread, which answers everything that
// is left, then the end of whoever asks and listens, then the destructor, on any
// thread.
#pragma once
#include <windows.h>
#include <algorithm>
#include <array>
#include <cstdint>
#include <exception>
#include <memory>
#include <mutex>
#include <optional>
#include <string>
#include <utility>
#include <vector>
#include "core/address.h"
#include "core/log.h"
#include "core/safety/guard.h"
#include "core/this_module.h"
#include "voices/edge/pages/edge_pages.h"
#include "voices/edge/pages/script_runner.h"
#include "voices/edge/engine/speech_engine.g.h"

namespace edgeplus::voices::service_pages {

// Called on Edge's UI thread, once for every request that was accepted. It has
// to return soon and must neither throw nor wait for another thread.
using ScriptListener = void (*)(void* context, const ScriptAnswer* answer);

// The features that need these pages: all are stood down when Edge's code
// faults here.
inline constexpr std::array kPageFeatures = {
    edge155::signatures::Feature::kClaudeVoices,
    edge155::signatures::Feature::kChatgptVoices};

// Closed at first: Open lets the scripts of a site through.
class PageBridge {
 public:
  // On the UI thread. Null when Windows has no window to give.
  [[nodiscard]] static std::unique_ptr<PageBridge> Create(
      ScriptListener listener, void* context) {
    auto bridge = std::make_unique<PageBridge>(listener, context);
    if (!bridge->window_) {
      Log("[pages] Windows has no window for the scripts");
      return nullptr;
    }
    return bridge;
  }

  PageBridge(ScriptListener listener, void* context)
      : runner_(std::make_shared<Runner>(
            EdgePages(),
            [listener, context](ScriptRequestId id, ScriptOutcome outcome,
                                const std::string& text) {
              const ScriptAnswer answer{.id = id,
                                        .outcome = outcome,
                                        .text = text.data(),
                                        .textLength = text.size()};
              listener(context, &answer);
            },
            [this] {
              PostMessageW(window_, kAdvanceMessage, 0, 0);
            })) {
    WNDCLASSEXW windowClass{sizeof(windowClass)};
    windowClass.lpfnWndProc = WindowProcedure;
    windowClass.hInstance = ThisModule();
    windowClass.lpszClassName = kClassName;
    RegisterClassExW(&windowClass);  // fails harmlessly if already registered
    window_ =
        CreateWindowExW(0, kClassName, nullptr, 0, 0, 0, 0, 0, HWND_MESSAGE,
                        nullptr, windowClass.hInstance, nullptr);
    if (window_) {
      SetWindowLongPtrW(window_, GWLP_USERDATA, ToParameter(this));
    }
  }

  // Only its own thread can destroy the window, so one that is still open loses
  // its procedure, which is about to be unmapped.
  ~PageBridge() {
    if (window_) {
      SetWindowLongPtrW(window_, GWLP_WNDPROC, ToParameter(DefWindowProcW));
    }
  }
  PageBridge(const PageBridge&) = delete;
  PageBridge& operator=(const PageBridge&) = delete;
  PageBridge(PageBridge&&) = delete;
  PageBridge& operator=(PageBridge&&) = delete;

  // On the UI thread: a voice that needs the site's pages is in use.
  void Open(Site site) {
    const std::scoped_lock lock(lock_);
    const bool isToBeOpened = window_ != nullptr && !IsOpenLocked(site);
    if (isToBeOpened) {
      openSites_.push_back(site);
    }
  }

  // Any thread; never waits. False unless its site is open: no answer comes
  // then.
  [[nodiscard]] bool Ask(const ScriptRequest& request) {
    std::string script(request.script, request.scriptLength);
    const std::scoped_lock lock(lock_);
    if (!IsOpenLocked(request.site)) {
      return false;
    }
    asked_.push_back(
        {.page = {.site = request.site, .profile = request.profile},
         .id = request.id,
         .script = std::move(script),
         .need = request.need});
    PostMessageW(window_, kAdvanceMessage, 0, 0);
    return true;
  }

  // The AskPage that Rust is given, with this bridge as its first argument.
  static bool AskFromRust(void* bridge, const ScriptRequest* request) noexcept {
    try {
      return static_cast<PageBridge*>(bridge)->Ask(*request);
    } catch (const std::exception&) {
      return false;
    }
  }

  // On the UI thread: that profile's pages are closed and its scripts end.
  void EndProfile(ProfileId profile) {
    TakeAsked();
    guard::Undo("a profile's pages", [runner = runner_.get(), profile] {
      runner->EndProfile(profile);
    });
  }

  // On the UI thread, at the switch-off of a site's voices: closes our pages of
  // it and answers what is left of its scripts with kClosed. Whoever still asks
  // for it is refused until it is opened again; the other sites go on.
  void Retire(Site site) {
    {
      const std::scoped_lock lock(lock_);
      std::erase(openSites_, site);
    }
    TakeAsked();
    guard::Undo("a site's pages going away", [runner = runner_.get(), site] {
      runner->EndSite(site, ScriptOutcome::kClosed);
    });
    ScheduleAdvance();
  }

  // On the UI thread, before unload: Retire, and nothing is taken any more. The
  // class would keep pointing into the freed DLL.
  void Close() {
    HWND window = nullptr;
    {
      const std::scoped_lock lock(lock_);
      window = std::exchange(window_, nullptr);
      openSites_.clear();
    }
    if (!window) {
      return;
    }
    TakeAsked();
    EndAll(ScriptOutcome::kClosed);
    DestroyWindow(window);
    UnregisterClassW(kClassName, ThisModule());
  }

 private:
  using Runner = ScriptRunner<EdgePages>;

  static constexpr wchar_t kClassName[] = L"EdgePlusServicePages";
  static constexpr UINT kAdvanceMessage = WM_APP;
  static constexpr UINT_PTR kTimerId = 1;

  [[nodiscard]] bool IsOpenLocked(Site site) const {
    return std::ranges::find(openSites_, site) != openSites_.end();
  }

  void TakeAsked() {
    std::vector<WantedScript> arrived;
    {
      const std::scoped_lock lock(lock_);
      arrived.swap(asked_);
    }
    const uint64_t now = GetTickCount64();
    for (WantedScript& wanted : arrived) {
      runner_->Ask(std::move(wanted), now);
    }
  }

  // After a fault, or with the feature stood down, no script runs any more.
  void Advance() {
    TakeAsked();
    const bool hasAdvanced = guard::Run(FeatureInUse(), "the service pages",
                                        [runner = runner_.get()] {
                                          runner->Advance(GetTickCount64());
                                        });
    if (!hasAdvanced) {
      for (const auto feature : kPageFeatures) {
        availability::StandDown(feature);
      }
      EndAll(ScriptOutcome::kNoPage);
    }
    ScheduleAdvance();
  }

  // The first of the features that is still on: guard::Run does nothing for one
  // that is off.
  [[nodiscard]] static edge155::signatures::Feature FeatureInUse() {
    const auto found = std::ranges::find_if(kPageFeatures, [](auto feature) {
      return availability::IsAvailable(feature);
    });
    return found == kPageFeatures.end() ? kPageFeatures.front() : *found;
  }

  void ScheduleAdvance() {
    const std::optional<uint64_t> wait = runner_->WakeAfter();
    if (!wait) {
      KillTimer(window_, kTimerId);
      return;
    }
    // Replaces the one that is running.
    SetTimer(window_, kTimerId, static_cast<UINT>(*wait), nullptr);
  }

  void EndAll(ScriptOutcome outcome) {
    guard::Undo("the pages going away", [runner = runner_.get()] {
      runner->ClosePages();
    });
    runner_->End(outcome);
  }

  static LRESULT CALLBACK WindowProcedure(HWND window, UINT message,
                                          WPARAM wparam, LPARAM lparam) {
    const bool isDue = message == kAdvanceMessage || message == WM_TIMER;
    if (!isDue) {
      return DefWindowProcW(window, message, wparam, lparam);
    }
    FromParameter<PageBridge*>(GetWindowLongPtrW(window, GWLP_USERDATA))
        ->Advance();
    return 0;
  }

  std::mutex lock_;
  // Null once closed. Changed on the UI thread only.
  HWND window_ = nullptr;
  // The sites whose scripts are let through.
  std::vector<Site> openSites_;
  std::vector<WantedScript> asked_;
  std::shared_ptr<Runner> runner_;
};

}  // namespace edgeplus::voices::service_pages
