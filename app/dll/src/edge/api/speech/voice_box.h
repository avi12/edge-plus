// voice_box.h — the "Voice options" box of Read Aloud: Edge's own page in a bubble
// under the bar, kept while it is hidden. Which pages are one, running a script in
// them, and how high the box is. UI thread only.
#pragma once
#include <cstddef>
#include <optional>
#include <string_view>
#include <vector>
#include "edge/api/binding.h"
#include "edge/api/page/scripts.h"
#include "edge/api/page/web_contents.h"
#include "edge/api/ui/views.h"
#include "edge/geom.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

inline constexpr std::string_view kReadAloudPagesUrl = "edge://read-aloud-bar/";
inline constexpr std::string_view kVoiceBoxUrl = "edge://read-aloud-bar/pane";

// Of every window and profile, the hidden ones too. No site can have this
// address.
[[nodiscard]] inline std::vector<void*> LiveVoiceBoxes() {
  return LivePagesWhere([](std::string_view url) {
    return url == kVoiceBoxUrl;
  });
}

// Those, and the bars their buttons are in.
[[nodiscard]] inline std::vector<void*> LiveReadAloudPages() {
  return LivePagesWhere([](std::string_view url) {
    return url.starts_with(kReadAloudPagesUrl);
  });
}

// The bubble `voiceBox` is in, a views::Widget; null while it is in no window.
[[nodiscard]] inline void* VoiceBoxWidget(void* voiceBox) {
  using WindowFn = const void*(__fastcall*)(void*);
  void* contentsView = Field<void*>(voiceBox, edge155::off::WEBCONTENTS_view);
  const void* window = VirtualFunction<WindowFn>(
      contentsView,
      edge155::off::WEBCONTENTSVIEW_top_level_window_slot)(contentsView);
  using WidgetFn = void*(__fastcall*)(const void*);
  return Callable<WidgetFn>(edge155::rva::Widget_GetWidgetForNativeWindow)(
      window);
}

// The ReadAloudSettingsBubbleView among the views under `root`, or null.
[[nodiscard]] inline void* FindVoiceBubble(void* root) {
  std::vector<void*> views{root};
  while (!views.empty()) {
    void* view = views.back();
    views.pop_back();
    if (HasVtable(view, edge155::rva::ReadAloudSettingsBubbleView_vftable)) {
      return view;
    }
    for (size_t i = 0; i < ViewChildCount(view); i++) {
      views.push_back(ViewChildAt(view, i));
    }
  }
  return nullptr;
}

// Where the window of `widget` is on the screen.
[[nodiscard]] inline Rect WidgetBounds(void* widget) {
  Rect bounds;
  using BoundsFn = Rect*(__fastcall*)(void*, Rect*);
  Callable<BoundsFn>(edge155::rva::Widget_GetWindowBoundsInScreen)(widget,
                                                                   &bounds);
  return bounds;
}

// Where the box `voiceBubble` is on the screen; nullopt while it is hidden.
[[nodiscard]] inline std::optional<Rect> OpenVoiceBubbleBounds(
    void* voiceBubble) {
  using WidgetFn = void*(__fastcall*)(void*);
  void* widget = VirtualFunction<WidgetFn>(
      voiceBubble, edge155::off::VIEW_get_widget_slot)(voiceBubble);
  using IsVisibleFn = bool(__fastcall*)(void*);
  const bool isOpen =
      widget != nullptr &&
      Callable<IsVisibleFn>(edge155::rva::Widget_IsVisible)(widget);
  if (!isOpen) {
    return std::nullopt;
  }
  return WidgetBounds(widget);
}

// How high Edge makes a box.
[[nodiscard]] inline int VoiceBubbleOwnHeight() {
  using LayoutFn = int(__fastcall*)(int);
  return Callable<LayoutFn>(edge155::rva::GetLayoutConstant)(
      edge155::off::LAYOUTCONSTANT_read_aloud_pane_height);
}

// How much more height a box asks for than Edge gives it.
[[nodiscard]] inline int VoiceBubbleGrowth(void* voiceBubble) {
  void* page =
      Field<void*>(voiceBubble, edge155::off::READALOUDBUBBLE_web_view);
  return ViewPreferredSize(page).height - VoiceBubbleOwnHeight();
}

// Has a box ask for `growth` more height than Edge gives it.
inline void SetVoiceBubbleGrowth(void* voiceBubble, int growth) {
  void* page =
      Field<void*>(voiceBubble, edge155::off::READALOUDBUBBLE_web_view);
  Size size = ViewPreferredSize(page);
  size.height = VoiceBubbleOwnHeight() + growth;
  SetViewPreferredSize(page, size);
}

// The same for the box of the page `voiceBox`, which follows at once when it is
// open. It is given its bounds here: Edge lets it grow by itself, but not shrink.
inline void ResizeVoiceBox(void* voiceBox, int growth) {
  void* widget = VoiceBoxWidget(voiceBox);
  if (!widget) {
    return;
  }
  void* root = Field<void*>(widget, edge155::off::WIDGET_root_view);
  void* voiceBubble = FindVoiceBubble(root);
  if (!voiceBubble) {
    return;
  }
  // Edge rounds the bounds it gives a box its own way: ours would move it.
  if (VoiceBubbleGrowth(voiceBubble) == growth) {
    return;
  }
  Rect bounds = WidgetBounds(widget);
  SetVoiceBubbleGrowth(voiceBubble, growth);
  LayoutImmediately(root);
  bounds.height = ViewPreferredSize(root).height;
  using SetBoundsFn = void(__fastcall*)(void*, const Rect*);
  Callable<SetBoundsFn>(edge155::rva::Widget_SetBounds)(widget, &bounds);
}

}  // namespace edgeplus::edge
