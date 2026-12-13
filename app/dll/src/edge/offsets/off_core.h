// off_core.h — struct field offsets: the Ask request, BindState, MultiContentsView.
#pragma once
#include <cstdint>

namespace edgeplus::edge155::off {
// --- struct field offsets ---
// AskCopilotRequest (0x160 bytes): the prompt string at +0, the type string
// ("text") at +0x18, a flag byte at +0x30 (SendPageContextualPromptToChat's last
// argument), the page text as an optional<string> at +0x38, an optional
// empty string at +0xd8 and (since 156) another optional<string> at +0x140.
inline constexpr uintptr_t ASKREQUEST_size = 0x180;
inline constexpr uintptr_t ASKREQUEST_type = 0x18;
inline constexpr uintptr_t ASKREQUEST_flag = 0x30;
inline constexpr uintptr_t ASKREQUEST_text = 0x38;
inline constexpr uintptr_t ASKREQUEST_trailing = 0xd8;
// base::internal::BindStateBase: the function that runs a callback, called
// with the BindState and the callback's arguments.
inline constexpr uintptr_t BIND_STATE_invoke = 0x8;
// --- MultiContentsView : public views::View, public views::LayoutManagerBase ---
// The View base is at +0; the LayoutManagerBase subobject is embedded at +0x338
// (verified: CalculateProposedLayout's `this` is that subobject, and it recovers
// the MCV with `lea r14,[this-0x338]` before calling the MCV-relative helpers).
inline constexpr uintptr_t MCV_layout_base = 0x338;
// ContentsContainerView** (vector begin)
inline constexpr uintptr_t MCV_containers_data = 0x360;
inline constexpr uintptr_t MCV_containers_count = 0x368;  // size_t
// EdgeMultiContentsResizeArea* (single)
inline constexpr uintptr_t MCV_resize_area = 0x3e8;
// SplitTabLayout enum (0 = one axis, != 0 the other)
inline constexpr uintptr_t MCV_orientation = 0x420;
inline constexpr uintptr_t MCV_split_ratio = 0x428;  // double (default 0.5)
// int (SetActiveIndex writes it)
inline constexpr uintptr_t MCV_active_index = 0x418;
// BrowserView* (arg to each container ctor)
inline constexpr uintptr_t MCV_browser_view = 0x348;
// Relative to the LayoutManagerBase subobject, not the View base: what
// CalculateProposedLayout reads there is the resize area. Unused.
inline constexpr uintptr_t MCV_drop_target_view = 0x0b0;

}  // namespace edgeplus::edge155::off
