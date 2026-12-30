// rva_toast.h — Edge's toasts (chrome/browser/ui/toasts): the small panel over
// a window's page that says one thing, may have a button, and closes by itself.
#pragma once
#include <cstdint>

namespace edgeplus::edge155::rva {
// --- a toast about a sign-in ---
// Every browser window has a ToastController and a ToastRegistry of its own,
// which ToastService makes with it. What a toast looks like is registered once
// as a ToastSpecification under a ToastId; what one says is in the ToastParams
// of a request to show it. The layouts are in off_toast.h.

// static ToastController*
// ToastController::MaybeGetForWebContents(WebContents*): of the window that has
// the page as a tab. Null for a page that is no tab.
inline constexpr uintptr_t ToastController_MaybeGetForWebContents = 0x101a8c80;
// bool ToastController::MaybeShowToast(this, ToastParams params): destroys
// `params`. False when a preference (kToastAlertLevel) holds such toasts back.
// A toast that is showing is closed first, and this one waits until it is gone.
inline constexpr uintptr_t ToastController_MaybeShowToast = 0x101a8d10;
// void ToastController::CloseToast(this, ToastCloseReason): fades out what is
// showing, then destroys it. A toast that is hidden goes without the fade.
inline constexpr uintptr_t ToastController_CloseToast = 0x101a8e80;
// void ToastController::UpdateToastWidgetVisibility(this, bool isShown)
inline constexpr uintptr_t ToastController_UpdateToastWidgetVisibility =
    0x28eae2e;
// void toasts::ToastView::UpdateRenderToastOverWebContentsAndPaint(this, bool):
// true puts the toast below its anchor's end, where half of it is above that
// otherwise.
inline constexpr uintptr_t ToastView_UpdateRenderToastOverWebContentsAndPaint =
    0x101aa0c6;
// static ExclusiveAccessManager* ExclusiveAccessManager::From(
// BrowserWindowInterface*), and bool
// FullscreenController::IsFullscreenForBrowser( this) of the controller in it
// (off::EXCLUSIVEACCESS_*): full screen by F11 or the menu, not a page's own.
inline constexpr uintptr_t ExclusiveAccessManager_From = 0x2876106;
inline constexpr uintptr_t FullscreenController_IsFullscreenForBrowser =
    0xf5b3120;
// ToastParams::ToastParams(this, ToastId), the only constructor but the move's.
inline constexpr uintptr_t ToastParams_ctor = 0x101a8ab0;
// void ToastRegistry::RegisterToast(this, ToastId,
// std::unique_ptr<ToastSpecification>*): takes it out of the pointer. CHECKs
// that the id is free, as ToastRegistry::GetToastSpecification CHECKs that it
// isn't: whether it is, only the map itself tells (off::TOASTREGISTRY_*).
inline constexpr uintptr_t ToastRegistry_RegisterToast = 0x3048730;
// ToastSpecification::ToastSpecification(this, PassKey, const
// gfx::VectorIcon&), PassKey being an empty class: no texts, no buttons.
inline constexpr uintptr_t ToastSpecification_ctor = 0xe795b0e;
// const gfx::VectorIcon kReadAloudIcon: Edge's own sign of Read Aloud.
inline constexpr uintptr_t kReadAloudIcon = 0x12de1848;
// void base::internal::DelayTimerBase::Reset(this): starts the wait anew, with
// the timer's delay and its task.
inline constexpr uintptr_t DelayTimerBase_Reset = 0x10fdbe0;
// BindStateHolder& base::internal::BindStateHolder::operator=(this,
// BindStateHolder&&): what assigning a callback does. Releases the old one.
inline constexpr uintptr_t BindStateHolder_move_assign = 0x10d7220;
// void BindState<...>::Destroy(const BindStateBase*) of a callback with nothing
// bound: frees off::BINDSTATE_unbound_size bytes of Edge's heap.
inline constexpr uintptr_t BindState_unbound_Destroy = 0x3001400;
// std::u16string l10n_util::GetStringUTF16(int message)
inline constexpr uintptr_t L10nUtil_GetStringUTF16 = 0x10a8360;
// WebContents* content::TtsUtteranceImpl::GetWebContents(this): the page whose
// text it is, null once that is gone.
inline constexpr uintptr_t TtsUtteranceImpl_GetWebContents = 0xf1ca170;
}  // namespace edgeplus::edge155::rva
