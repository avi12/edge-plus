// find.h — the enhanced find, through Edge's own find bar, which stays the only
// UI. A RegExp, or a question for the browser assistant (Copilot) about which
// paragraphs answer it, is searched by us instead of Edge; anything else is
// Edge's own search, untouched. Matches are drawn with the CSS Custom Highlight
// API (find_scripts.h), so the page's DOM is not touched, and the count and any
// status go in the bar's own label. This header installs the detours
// (find_detours.h) and turns the feature on and off; its parts are the other
// find_*.h headers.
#pragma once
#include <windows.h>
#include <array>
#include <vector>
#include "assistant/assistant_chat.h"
#include "core/shared/channel.h"
#include "core/log.h"
#include "edge/api/binding.h"
#include "edge/offsets.h"
#include "find/bar/find_bar_session.h"
#include "find/bar/find_bar_width.h"
#include "find/find_detours.h"
#include "find/bar/find_options.h"
#include "find/search/find_poll.h"
#include "find/find_session.h"
#include "find/bar/find_status.h"
#include "find/text/find_text.h"
#include "find/bar/find_toggles.h"

namespace edgeplus::find {

inline std::array<edge::HookSite, 8> HookSites() {
  return {
      edge::HookAt(edge155::rva::FindBarView_Find, h_find, &o_find),
      edge::HookAt(edge155::rva::FindBarView_FindNext, h_find_next,
                   &o_find_next),
      edge::HookAt(edge155::rva::FindBarView_HandleKeyEvent, h_handle_key_event,
                   &o_handle_key_event),
      edge::HookAt(edge155::rva::FindBarController_EndFindSession,
                   h_end_find_session, &o_end_find_session),
      edge::HookAt(edge155::rva::FindBarView_EdgeMaybeAddFindOptionsView,
                   h_add_options_view, &o_add_options_view),
      edge::HookAt(edge155::rva::FindBarView_EdgeToggleFindOptions,
                   h_toggle_options, &o_toggle_options),
      edge::HookAt(edge155::rva::FindInPageOptionToggleView_OnButtonToggled,
                   h_button_toggled, &o_button_toggled),
      edge::HookAt(
          edge155::rva::
              FindInPageOptionToggleView_EdgeOnActiveWebContentsChanged,
          h_active_contents_changed, &o_active_contents_changed),
  };
}

// Re-enabled after the split's MH_ALL_HOOKS turns everything off; with the find
// switched off they pass through.
inline bool EnableAll() {
  return edge::EnableHooks(HookSites());
}

inline bool Install() {
  return edge::InstallHooks(HookSites(), "find");
}

inline void Tick() {
  DropStale();
  for (auto& [mcv, session] : Sessions()) {
    if (IsHoldingWidth(session)) {
      ApplyBarWidth(session,
                    OptionOf(session.findBarView) == find_text::Option::kAsk);
    }
  }
  TurnSpinners();
  assistant_chat::Tick();
  StopTimerIfIdle();
}

inline void RemoveAll() {
  DropStale();
  CloseAll();
  assistant_chat::RemoveAll();
  Sessions().clear();
  if (channel::g_window) {
    KillTimer(channel::g_window, kTimerId);
  }
}

inline void Apply(bool isEnabled) {
  const bool isTurningOff = g_isEnabled && !isEnabled;
  const bool isChanging = g_isEnabled != isEnabled;
  if (isChanging) {
    Log("[find] switched %s", isEnabled ? "on" : "off");
  }
  DropStale();
  std::vector<void*> bars;
  for (const auto& [mcv, session] : Sessions()) {
    if (session.findBarView) {
      bars.push_back(session.findBarView);
    }
  }
  g_isEnabled = isEnabled;
  if (isTurningOff) {
    RemoveAll();
  }
  if (isChanging) {
    for (void* findBarView : bars) {
      SyncToggles(findBarView);
    }
  }
}

}  // namespace edgeplus::find
