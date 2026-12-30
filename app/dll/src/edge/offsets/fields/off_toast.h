// off_toast.h — struct field offsets of Edge's toasts (rva_toast.h), read from
// the constructors, ShowToast and CreateToast, and the numbers they go by.
#pragma once
#include <cstddef>
#include <cstdint>

namespace edgeplus::edge155::off {
// --- ToastController ---
inline constexpr uintptr_t TOASTCONTROLLER_browser_window_interface = 0x50;
inline constexpr uintptr_t TOASTCONTROLLER_registry = 0x58;  // ToastRegistry*
// bool: a request waits for the toast that is showing to go.
inline constexpr uintptr_t TOASTCONTROLLER_has_queued_params = 0x128;
// std::optional<ToastId> of what is showing: the id, then whether there is one.
inline constexpr uintptr_t TOASTCONTROLLER_current_id = 0x130;
inline constexpr uintptr_t TOASTCONTROLLER_has_current_id = 0x134;
// base::OneShotTimer that closes a toast, 8 s (4 s without a button) after it
// was shown, and the timer's delay in microseconds.
inline constexpr uintptr_t TOASTCONTROLLER_close_timer = 0x140;
inline constexpr uintptr_t TIMER_delay = 0x40;
// toasts::ToastView* of what is showing, else null.
inline constexpr uintptr_t TOASTCONTROLLER_view = 0x208;
// --- ExclusiveAccessManager ---
// ExclusiveAccessContext*, null as its window goes away; the
// FullscreenController follows, and asks it.
inline constexpr uintptr_t EXCLUSIVEACCESS_context = 0xc0;
inline constexpr uintptr_t EXCLUSIVEACCESS_fullscreen_controller = 0xc8;
// --- ToastRegistry ---
// Nothing but a std::map<ToastId, std::unique_ptr<ToastSpecification>>. Its
// root node, null when it is empty; and of a node: the ones before and after
// it, its id and the ToastSpecification*.
inline constexpr uintptr_t TOASTREGISTRY_root = 0x8;
inline constexpr uintptr_t TOASTREGISTRY_NODE_before = 0x0;
inline constexpr uintptr_t TOASTREGISTRY_NODE_after = 0x8;
inline constexpr uintptr_t TOASTREGISTRY_NODE_id = 0x20;
inline constexpr uintptr_t TOASTREGISTRY_NODE_specification = 0x28;
// --- ToastParams ---
inline constexpr size_t TOASTPARAMS_size = 0xc8;
// std::vector<std::u16string>, for the placeholders of the button's text.
inline constexpr uintptr_t TOASTPARAMS_button_replacements = 0x20;
// std::optional<std::u16string>: the text, instead of the specification's.
inline constexpr uintptr_t TOASTPARAMS_body_override = 0x40;
inline constexpr uintptr_t TOASTPARAMS_has_body_override = 0x58;
// --- ToastSpecification ---
inline constexpr size_t TOASTSPECIFICATION_size = 0x30;
// int: the text's message; 0 when every request brings a text of its own. No
// toast of Edge's has 0.
inline constexpr uintptr_t TOASTSPECIFICATION_body_message = 0x8;
// bool: an X. A toast with a button must have it (Edge's builder CHECKs that).
inline constexpr uintptr_t TOASTSPECIFICATION_has_close_button = 0xc;
// std::optional<int>: the message of the button's text.
inline constexpr uintptr_t TOASTSPECIFICATION_button_message = 0x10;
inline constexpr uintptr_t TOASTSPECIFICATION_has_button_message = 0x14;
// base::RepeatingCallback<void(BrowserWindowInterface*)>. CHECKed not to be
// null whenever the toast is shown.
inline constexpr uintptr_t TOASTSPECIFICATION_button_callback = 0x18;
// bool: another tab or page in front doesn't close it.
inline constexpr uintptr_t TOASTSPECIFICATION_is_global = 0x28;
// --- libc++ std::vector ---
// The first element, how many there are, and for how many there is room.
inline constexpr uintptr_t VECTOR_size = 0x8;
inline constexpr uintptr_t VECTOR_capacity = 0x10;
// --- base::internal::BindState with nothing bound ---
inline constexpr size_t BINDSTATE_unbound_size = 0x28;

// ToastId::kMultistepFilterSuggestionRecent: named in Edge's own list (an id
// that isn't crashes in GetToastName as the toast closes), and never registered
// in this build, by ToastService::RegisterToasts or anything else.
inline constexpr int32_t TOASTID_unregistered = 0x20;
// toasts::ToastCloseReason::kAbort, what Edge gives when a tab change closes
// one.
inline constexpr int32_t TOASTCLOSEREASON_abort = 6;
// A message that is only "$1" in every language.
inline constexpr int32_t MESSAGE_only_a_placeholder = 7432;
}  // namespace edgeplus::edge155::off
