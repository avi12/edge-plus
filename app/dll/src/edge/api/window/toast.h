// toast.h — a toast of Edge's own over a window's page, with a text and a
// button of ours: Edge draws, themes, announces, places and closes it. It never
// takes the focus. UI thread only.
//
// Edge registers what a toast looks like under an id, and we register one more,
// once per window, under an id that this build of Edge names and leaves free.
// Edge keeps it as long as the window. While a toast of ours isn't showing,
// everything in it is Edge's own code, and Edge may keep it after this DLL is
// gone. Only the button's callback is ours, for as long as the toast is there:
// CloseToast before the DLL goes, and WaitForCallbacks (in_flight.h) until Edge
// let go of it.
#pragma once
#include <array>
#include <chrono>
#include <cstdint>
#include <functional>
#include <new>
#include <string_view>
#include <utility>
#include "core/address.h"
#include "core/log.h"
#include "edge/api/binding.h"
#include "edge/api/callback.h"
#include "edge/api/memory.h"
#include "edge/api/strings.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

struct Toast {
  // One line. A window too narrow for it cuts its end.
  std::string_view text;
  std::string_view buttonLabel;
  // The button was pressed, by any means: once, and Edge closes the toast then.
  std::function<void()> onButtonPress;
  // How long it is there when nobody closes it.
  std::chrono::microseconds stay{};
};

namespace toast_internal {

// A placeholder's text is all that the button says.
inline constexpr std::u16string_view kPlaceholder = u"$1";

[[nodiscard]] inline void* ControllerOf(void* webContents) {
  using GetFn = void*(__fastcall*)(void*);
  return Callable<GetFn>(edge155::rva::ToastController_MaybeGetForWebContents)(
      webContents);
}

// What is registered in the controller's window under the id we use, or null.
[[nodiscard]] inline void* SpecificationUnderOurId(void* controller) {
  void* registry =
      Field<void*>(controller, edge155::off::TOASTCONTROLLER_registry);
  void* node = Field<void*>(registry, edge155::off::TOASTREGISTRY_root);
  while (node) {
    const auto id = Field<int32_t>(node, edge155::off::TOASTREGISTRY_NODE_id);
    const bool isFound = id == edge155::off::TOASTID_unregistered;
    if (isFound) {
      return Field<void*>(node, edge155::off::TOASTREGISTRY_NODE_specification);
    }
    const bool isAfter = id < edge155::off::TOASTID_unregistered;
    node =
        Field<void*>(node, isAfter ? edge155::off::TOASTREGISTRY_NODE_after
                                   : edge155::off::TOASTREGISTRY_NODE_before);
  }
  return nullptr;
}

// Our specification in the controller's window, null before the first toast.
[[nodiscard]] inline void* SpecificationIn(void* controller) {
  void* specification = SpecificationUnderOurId(controller);
  // Edge's all have a text of their own.
  const bool isOurs =
      specification != nullptr &&
      Field<int32_t>(specification,
                     edge155::off::TOASTSPECIFICATION_body_message) == 0;
  return isOurs ? specification : nullptr;
}

// Whether the message we give the button in every language is still what the
// button's text can be put in: messages are renumbered from build to build.
[[nodiscard]] inline bool CanLabelButton() {
  U16String message{};
  using GetFn = void*(__fastcall*)(void*, int32_t);
  Callable<GetFn>(edge155::rva::L10nUtil_GetStringUTF16)(
      &message, edge155::off::MESSAGE_only_a_placeholder);
  const bool canLabel =
      LibcxxStringCharacters<char16_t>(&message) == kPlaceholder;
  FreeU16String(&message);
  return canLabel;
}

// A base::RepeatingCallback that does nothing and is Edge's own code alone.
[[nodiscard]] inline const void* MakeIdleCallback() {
  const void* bindState = EdgeNew(edge155::off::BINDSTATE_unbound_size);
  using BaseCtor = void*(__fastcall*)(const void*, const void*, const void*);
  Callable<BaseCtor>(edge155::rva::BindStateBase_ctor)(
      bindState, At(edge155::rva::ContentSettingBubbleModel_EmptyVirtual),
      At(edge155::rva::BindState_unbound_Destroy));
  return bindState;
}

// Hands `callback` to the specification, which lets go of the one it had.
inline void SetButtonCallback(void* specification, const void* callback) {
  using AssignFn = void*(__fastcall*)(void*, const void**);
  Callable<AssignFn>(edge155::rva::BindStateHolder_move_assign)(
      SubobjectAt(specification,
                  edge155::off::TOASTSPECIFICATION_button_callback),
      &callback);
}

// The icon of Read Aloud, an X and a button; not tied to the tab that was in
// front.
[[nodiscard]] inline void* RegisterIn(void* controller) {
  if (SpecificationUnderOurId(controller)) {
    Log("[err] Edge has a toast of its own under the id of ours");
    return nullptr;
  }
  void* specification = EdgeNew(edge155::off::TOASTSPECIFICATION_size);
  using ConstructorFn = void*(__fastcall*)(void*, const void*, const void*);
  Callable<ConstructorFn>(edge155::rva::ToastSpecification_ctor)(
      specification, nullptr, At(edge155::rva::kReadAloudIcon));
  Field<bool>(specification,
              edge155::off::TOASTSPECIFICATION_has_close_button) = true;
  Field<int32_t>(specification,
                 edge155::off::TOASTSPECIFICATION_button_message) =
      edge155::off::MESSAGE_only_a_placeholder;
  Field<bool>(specification,
              edge155::off::TOASTSPECIFICATION_has_button_message) = true;
  Field<bool>(specification, edge155::off::TOASTSPECIFICATION_is_global) = true;
  SetButtonCallback(specification, MakeIdleCallback());
  const void* owner = specification;
  using RegisterFn = void(__fastcall*)(void*, int32_t, const void**);
  Callable<RegisterFn>(edge155::rva::ToastRegistry_RegisterToast)(
      Field<void*>(controller, edge155::off::TOASTCONTROLLER_registry),
      edge155::off::TOASTID_unregistered, &owner);
  return SpecificationIn(controller);
}

// What this toast says, for MaybeShowToast to own.
class Request {
 public:
  Request(std::string_view text, std::string_view buttonLabel) {
    using ConstructorFn = void*(__fastcall*)(void*, int32_t);
    Callable<ConstructorFn>(edge155::rva::ToastParams_ctor)(
        params_.data(), edge155::off::TOASTID_unregistered);
    Utf8ToUtf16(&Field<U16String>(params_.data(),
                                  edge155::off::TOASTPARAMS_body_override),
                text);
    Field<bool>(params_.data(), edge155::off::TOASTPARAMS_has_body_override) =
        true;
    auto* label = static_cast<U16String*>(EdgeNew(sizeof(U16String)));
    Utf8ToUtf16(label, buttonLabel);
    void* labels = SubobjectAt(params_.data(),
                               edge155::off::TOASTPARAMS_button_replacements);
    Field<U16String*>(labels, 0) = label;
    Field<size_t>(labels, edge155::off::VECTOR_size) = 1;
    Field<size_t>(labels, edge155::off::VECTOR_capacity) = 1;
  }

  // Once: Edge destroys what it was given.
  [[nodiscard]] bool ShowIn(void* controller) {
    using ShowFn = bool(__fastcall*)(void*, void*);
    return Callable<ShowFn>(edge155::rva::ToastController_MaybeShowToast)(
        controller, params_.data());
  }

 private:
  alignas(void*) std::array<uint8_t, edge155::off::TOASTPARAMS_size> params_{};
};

[[nodiscard]] inline bool IsShowingOurs(void* controller) {
  return Field<bool>(controller,
                     edge155::off::TOASTCONTROLLER_has_current_id) &&
         Field<int32_t>(controller, edge155::off::TOASTCONTROLLER_current_id) ==
             edge155::off::TOASTID_unregistered;
}

// Has the toast that was just shown closed after `stay`, not after Edge's 8 s.
inline void KeepFor(void* controller, std::chrono::microseconds stay) {
  void* timer =
      SubobjectAt(controller, edge155::off::TOASTCONTROLLER_close_timer);
  Field<int64_t>(timer, edge155::off::TIMER_delay) = stay.count();
  using ResetFn = void(__fastcall*)(void*);
  Callable<ResetFn>(edge155::rva::DelayTimerBase_Reset)(timer);
}

[[nodiscard]] inline bool IsFullScreen(void* controller) {
  using FromFn = void*(__fastcall*)(void*);
  void* exclusiveAccess =
      Callable<FromFn>(edge155::rva::ExclusiveAccessManager_From)(Field<void*>(
          controller, edge155::off::TOASTCONTROLLER_browser_window_interface));
  const bool canTell =
      exclusiveAccess != nullptr &&
      Field<void*>(exclusiveAccess, edge155::off::EXCLUSIVEACCESS_context) !=
          nullptr;
  using IsFullscreenFn = bool(__fastcall*)(void*);
  return canTell &&
         Callable<IsFullscreenFn>(
             edge155::rva::FullscreenController_IsFullscreenForBrowser)(
             SubobjectAt(exclusiveAccess,
                         edge155::off::EXCLUSIVEACCESS_fullscreen_controller));
}

// Edge has the middle of a toast on the end of the toolbar. In full screen that
// is the top of the screen, and half of the toast would be outside.
inline void KeepOnScreen(void* controller) {
  const void* view =
      Field<const void*>(controller, edge155::off::TOASTCONTROLLER_view);
  const bool isCutOff = view != nullptr && IsFullScreen(controller);
  if (isCutOff) {
    using PutBelowFn = void(__fastcall*)(const void*, bool);
    Callable<PutBelowFn>(
        edge155::rva::ToastView_UpdateRenderToastOverWebContentsAndPaint)(view,
                                                                          true);
  }
}

}  // namespace toast_internal

// Shows `toast` in the window that has `webContents` as a tab, whichever tab is
// in front there. A toast already showing goes first; ours then comes after it
// and stays 8 s. False when nothing will be shown: the page is no tab, the
// user's settings hold toasts back, or this build has no words for the button.
[[nodiscard]] inline bool ShowToast(void* webContents, Toast toast) {
  void* controller = toast_internal::ControllerOf(webContents);
  const bool canShow =
      controller != nullptr && toast_internal::CanLabelButton();
  if (!canShow) {
    return false;
  }
  void* specification = toast_internal::SpecificationIn(controller);
  if (!specification) {
    specification = toast_internal::RegisterIn(controller);
  }
  if (!specification) {
    return false;
  }
  // While the toast fades the button can still be pressed.
  toast_internal::SetButtonCallback(
      specification, MakeCallback([onPress = std::move(toast.onButtonPress),
                                   isPressed = false](void*) mutable {
        const bool isFirstPress = !std::exchange(isPressed, true);
        if (isFirstPress) {
          onPress();
        }
      }));
  const bool isTaken =
      toast_internal::Request(toast.text, toast.buttonLabel).ShowIn(controller);
  const bool isWaiting =
      isTaken &&
      Field<bool>(controller, edge155::off::TOASTCONTROLLER_has_queued_params);
  if (isWaiting) {
    return true;
  }
  // The toast has the callback by now, and it alone is to keep it.
  toast_internal::SetButtonCallback(specification,
                                    toast_internal::MakeIdleCallback());
  if (isTaken) {
    toast_internal::KeepFor(controller, toast.stay);
    toast_internal::KeepOnScreen(controller);
  }
  return isTaken;
}

// Takes back what we gave the window that has `webContents` as a tab: a toast
// of ours that is showing closes, without Edge's fade, which a window that
// isn't drawn never finishes; one that still waits will come with a button that
// only closes it.
inline void CloseToast(void* webContents) {
  void* controller = toast_internal::ControllerOf(webContents);
  void* specification =
      controller ? toast_internal::SpecificationIn(controller) : nullptr;
  if (!specification) {
    return;
  }
  toast_internal::SetButtonCallback(specification,
                                    toast_internal::MakeIdleCallback());
  if (!toast_internal::IsShowingOurs(controller)) {
    return;
  }
  using SetVisibleFn = void(__fastcall*)(void*, bool);
  Callable<SetVisibleFn>(
      edge155::rva::ToastController_UpdateToastWidgetVisibility)(controller,
                                                                 false);
  using CloseFn = void(__fastcall*)(void*, int32_t);
  Callable<CloseFn>(edge155::rva::ToastController_CloseToast)(
      controller, edge155::off::TOASTCLOSEREASON_abort);
}

}  // namespace edgeplus::edge
