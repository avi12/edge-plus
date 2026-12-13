// off_views.h — struct field offsets: views::View, events, ProposedLayout, ChildLayout.
#pragma once
#include <cstdint>

namespace edgeplus::edge155::off {
// --- views::View ---
// View* parent_ (null at the widget's root view)
inline constexpr uintptr_t VIEW_parent = 0x198;
// View** children_ data, the size-based vector before VIEW_child_count
inline constexpr uintptr_t VIEW_children = 0x1a0;
// size_t: the number of children (AddChildViewAt's "at the end" index)
inline constexpr uintptr_t VIEW_child_count = 0x1a8;
// gfx::Rect bounds_ in parent coords (GetLocalBounds reads size @+0x1d0)
inline constexpr uintptr_t VIEW_bounds = 0x1c8;

// --- ui::Event / ui::KeyEvent ---
// ui::EventType @+0xc (key pressed / released); a KeyEvent's key_code
// (ui::KeyboardCode, the Windows VK) @+0xb0.
inline constexpr uintptr_t EVENT_type = 0xc;
inline constexpr int EVENT_type_key_pressed = 7;
inline constexpr int EVENT_type_key_released = 8;
inline constexpr uintptr_t KEYEVENT_key_code = 0xb0;

// --- ui::LocatedEvent ---
// (LocatedEvent ctor): location_ @+0xb0, root_location_ @+0xb8, each a
// gfx::PointF; the root location is in the window's DIPs.
inline constexpr uintptr_t EVENT_root_location = 0xb8;

// --- views::ProposedLayout ---
// The out-param CalculateProposedLayout fills (0x190 bytes, which it clears).
inline constexpr uintptr_t PL_host_size = 0x00;  // gfx::Size {int w, int h}
// absl::InlinedVector<ChildLayout, 8>, as ApplyLayout reads it: a size word
// (count << 1, bit 0 set once the entries moved to the heap), then either the
// 8 entries inline or {ChildLayout* data, size_t capacity}. PL_child_layouts is
// the vector itself, the `this` EmplaceBack takes.
inline constexpr uintptr_t PL_child_layouts = 0x08;
inline constexpr uintptr_t PL_child_size_word = 0x08;
inline constexpr uint64_t PL_child_on_heap = 1;
inline constexpr int PL_child_count_shift = 1;
inline constexpr uintptr_t PL_child_entries = 0x10;

// --- views::ChildLayout ---
// The element of PL_child_layouts; stride 0x30, from ApplyLayout.
inline constexpr uintptr_t CL_stride = 0x30;
inline constexpr uintptr_t CL_child = 0x00;    // views::View*
inline constexpr uintptr_t CL_visible = 0x08;  // bool
inline constexpr uintptr_t CL_bounds = 0x0c;   // gfx::Rect {int x, y, w, h}
// views::SizeBounds {SizeBound w{val,has}, h{val,has}}
inline constexpr uintptr_t CL_avail = 0x1c;

// extensions::ExtensionRegistry's ExtensionSets: enabled at +8 (AddEnabled),
// disabled at +0x28 (RemoveDisabled, EnableExtension).
inline constexpr uintptr_t REGISTRY_enabled_set = 0x08;
inline constexpr uintptr_t REGISTRY_disabled_set = 0x28;

// ContentSettingBubbleModel's vtable slot (byte offset) for OnDoneButtonClicked,
// the accept callback ContentSettingBubbleContents' ctor binds (`vcall'{56}`).
inline constexpr uintptr_t BubbleModel_OnDoneButtonClicked_slot = 0x38;
// The decision PermissionDecided reads: the value at +0 (0 = Allow) and, at +8,
// whether there is one (1) or the prompt was dismissed (0).
inline constexpr uintptr_t PERMISSION_DECISION_value = 0x0;
inline constexpr uintptr_t PERMISSION_DECISION_has_value = 0x8;
// ProtocolHandlerRegistry's live ignored list, a size-based libc++ vector
// {ProtocolHandler* data, size_t size, size_t capacity} at +0x28: read as
// `[rcx+0x28]` + `[rcx+0x30] * 0xe0` by RemoveIgnoredHandler,
// SilentlyHandleRegisterHandlerRequest and GetIgnoredHandlers.
inline constexpr uintptr_t RPH_REGISTRY_ignored_data = 0x28;
inline constexpr uintptr_t RPH_REGISTRY_ignored_size = 0x30;
// sizeof(custom_handlers::ProtocolHandler): the stride of every handler
// vector, and what the copy constructor fills (its last field is at +0xd0..0xe0).
inline constexpr size_t PROTOCOL_HANDLER_size = 0xe0;

// --- gfx::Rect field offsets within CL_bounds ---
inline constexpr uintptr_t RECT_x = 0x0;
inline constexpr uintptr_t RECT_y = 0x4;
inline constexpr uintptr_t RECT_w = 0x8;
inline constexpr uintptr_t RECT_h = 0xc;

}  // namespace edgeplus::edge155::off
