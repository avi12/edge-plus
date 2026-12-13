// rva_features.h — protocol handlers, remote debugging, the browser assistant, page scripts, live preview.
#pragma once
#include <cstdint>

namespace edgeplus::edge155::rva {
// --- web protocol handlers (docs/re/protocol-handlers.md) ---
// A site's registerProtocolHandler without a user gesture lights the omnibox
// handler icon; its bubble (Allow / Deny / Ignore, Ignore preselected) commits
// the selected radio from ContentSettingBubbleContents::WindowClosing, so ANY
// close - Esc, the X, a click elsewhere - commits Ignore and writes the ignored
// list. void ContentSettingRPHBubbleModel::CommitChanges(this): performs the
// selected radio's action, then clears the pending handler (hides the icon).
inline constexpr uintptr_t ContentSettingRPHBubbleModel_CommitChanges =
    0xffdb860;
// The bubble model's vftable. Its Done button is the dialog's accept callback,
// bound to the model's virtual at off::BubbleModel_OnDoneButtonClicked_slot
// (a `vcall'{56}` thunk); for this model that slot holds the base class's empty
// virtual below, so it is the one place that sees Done as distinct from every
// other way the bubble closes.
inline constexpr uintptr_t ContentSettingRPHBubbleModel_vftable = 0x11f5bd30;
// The shared empty virtual (`ret`) the slot holds before we point it at ours.
inline constexpr uintptr_t ContentSettingBubbleModel_EmptyVirtual = 0xe856cb0;
// void RegisterProtocolHandlerPermissionRequest::PermissionDecided(this,
// const Decision* decision): Edge's permission prompt (the user-gesture path).
// With a decision, 0 (Allow) accepts and EVERY other value ignores - including
// Edge's "Just this time", which Chromium's prompt never offers for handlers.
// No decision (the prompt dismissed) does nothing. Decision layout:
// off::PERMISSION_DECISION_*.
inline constexpr uintptr_t
    RegisterProtocolHandlerPermissionRequest_PermissionDecided = 0x1079d9e0;
// Lifting the blocks: once a handler is ignored, Edge drops every later request
// from it, so the icon never returns. While the feature turns on, the DLL
// lifts each one with Edge's own call (the bubble's Allow path makes it too).
// ProtocolHandlerRegistry* ProtocolHandlerRegistryFactory::GetForBrowserContext(
// BrowserContext*): the profile's registry (GetServiceForBrowserContext, create).
inline constexpr uintptr_t ProtocolHandlerRegistryFactory_GetForBrowserContext =
    0x26d1528;
// void ProtocolHandlerRegistry::RemoveIgnoredHandler(this, const
// ProtocolHandler& handler, bool save): erases the handler from the user's
// ignored list and, unless policy also ignores it, from the live ignored list
// (off::RPH_REGISTRY_ignored_*), then notifies. `save` (Edge's addition; the
// bubble passes 1) writes the prefs. Its second erase compares against
// `handler` while shifting the very vector it erases from, so `handler` must
// be a copy, never an element of that list.
inline constexpr uintptr_t ProtocolHandlerRegistry_RemoveIgnoredHandler =
    0x1079e424;
// ProtocolHandler::ProtocolHandler(this, const ProtocolHandler& other): the
// copy constructor (what vector<ProtocolHandler>'s copy, used by
// GetIgnoredHandlers, calls per element), not the by-field one.
inline constexpr uintptr_t ProtocolHandler_CopyConstructor = 0x29ab586;
// ProtocolHandler::~ProtocolHandler(this): frees its strings and GURL.
inline constexpr uintptr_t ProtocolHandler_Destructor = 0x2a64648;

// --- remote debugging prompt (docs/re/remote-debugging-prompt.md) ---
// void ChromeDevToolsManagerDelegate::AcceptDebugging(this,
// OnceCallback<void(AcceptConnectionResult)> callback): shows "Allow remote
// debugging?" and runs the callback with the button's answer. The callback
// arrives as a pointer to its one BindState pointer.
inline constexpr uintptr_t ChromeDevToolsManagerDelegate_AcceptDebugging =
    0x10887310;
// The dialog's controller: its constructor(this, Browser*, callback) shows the
// dialog, and void Answer(this, AcceptConnectionResult), behind each button,
// runs the callback, closes the dialog and frees the controller.
inline constexpr uintptr_t DebuggingPrompt_Constructor = 0x10d39e82;
inline constexpr uintptr_t DebuggingPrompt_Answer = 0x10d39ee8;
// Releases the BindState a callback holds (its destructor), given a pointer to
// that one pointer.
inline constexpr uintptr_t CallbackHolder_Release = 0x1031d00;

// --- the browser assistant's toolbar button ---
// The button's vftables (one per base; EdgeCopilotToolbarLabelButton has
// multiple inheritance). A view is a chat button when its object+0 vptr is any
// of these, so the recognition does not depend on which base is primary.
inline constexpr uintptr_t CopilotButton_vftables[] = {
    0x12059170, 0x12059190, 0x120591b0, 0x120591d0, 0x12059210, 0x12059260,
    0x12059278, 0x12059290, 0x120592c0, 0x12059370, 0x12059390, 0x120593d0,
    0x120593e8, 0x12059400, 0x12059430, 0x12059448};

// The vftable of an EdgeTab's view. One class serves both layouts: a row of the
// vertical tab list and a tab of the horizontal strip share it (found by
// tabrows::Dump), so only the tab's layout mode (EDGETAB_layout_controller)
// tells them apart.
inline constexpr uintptr_t EdgeTab_vftable = 0x123b7d28;
// EdgeCopilotDropdownMenuButton: the chevron beside the chat pill (a sibling in
// EdgeCopilotToolbarSplitButtonContainer). Its constructor sets both its tooltip
// and its accessible name from the formatted string "$1 menu"; the vftables
// are matched like the chat button's.
inline constexpr uintptr_t CopilotDropdownButton_vftables[] = {
    0x12058c80, 0x12058ca0, 0x12058cc0, 0x12058ce0, 0x12058d20,
    0x12058d70, 0x12058d88, 0x12058da0, 0x12058dd0, 0x12058e80,
    0x12058ea0, 0x12058ee0, 0x12058ef8};
// bool IsConsumerCopilotLabelButtonWithDropdownEnabled(bool): the one question
// EdgeToolbarView::CreateDiscoverButtonIfNecessary asks (through
// IsCopilotLabeledButtonWithDropdownEnabled) before building the chevron's
// split-button container for a personal profile; false builds the bare chat
// button. See docs/re/removed-gemini-integration.md section 12.
inline constexpr uintptr_t Copilot_IsConsumerLabelButtonWithDropdownEnabled =
    0x2a22759;
// void EdgeToolbarView::CreateDiscoverButtonIfNecessary(this = the toolbar's
// secondary base, EDGETOOLBAR_discoverBase into the toolbar): builds the chat
// button, inside a split-button container with its chevron when
// IsConsumerCopilotLabelButtonWithDropdownEnabled says so. It does not check
// for a button already built, and stores the new one in EDGETOOLBAR_chatButton.
inline constexpr uintptr_t EdgeToolbarView_CreateDiscoverButtonIfNecessary =
    0x2a224d0;
// --- running a script in a page, and reading a tab ---
// RenderFrameHost* WebContentsImpl::GetPrimaryMainFrame(this): `mov rax,
// [rcx+0x968]; ret`, the one-line getter in the block that also holds
// GetController (158: it sat at +0x980 in 157, in the same block).
inline constexpr uintptr_t WebContentsImpl_GetPrimaryMainFrame = 0x11ba2b0;
// WebContentsImpl::ForEachRenderFrameHost(this, FunctionRef<void(RenderFrameHost*)>*):
// every frame of a page, main frame first. A FunctionRef is {object, invoker}:
// the invoker is called (object, frame). RenderFrameHostImpl::GetLastCommittedURL
// (frame) is the frame's GURL.
inline constexpr uintptr_t WebContentsImpl_ForEachRenderFrameHost = 0x24f31a0;
inline constexpr uintptr_t RenderFrameHostImpl_GetLastCommittedURL = 0x11b9d20;
// const std::string& GURL::spec(this).
inline constexpr uintptr_t GURL_spec = 0x1034bb0;
// bool RenderFrameHostImpl::IsRenderFrameLive(this): false for a discarded tab.
inline constexpr uintptr_t RenderFrameHostImpl_IsRenderFrameLive = 0x1038d20;
// void RenderFrameHostImpl::ExecuteJavaScriptInIsolatedWorld(this,
// const std::u16string*, JavaScriptResultCallback* (a OnceCallback<void(Value)>,
// moved from), int worldId). The main-world ExecuteJavaScript CHECKs
// CanExecuteJavaScript, which a web page fails, so this is the one to call.
// 158's entry is a hot stub (the world-id and null-callback test) that jumps
// into the cold body at 0x5bc5e9a, as 157's single function did.
inline constexpr uintptr_t
    RenderFrameHostImpl_ExecuteJavaScriptInIsolatedWorld = 0xf2263e0;
// void RenderFrameHostImpl::ExecuteJavaScript(this, const std::u16string*,
// JavaScriptResultCallback*): the page's own (main) world, the vtable slot just
// before the isolated one (0x123b7b38 - 8). It CHECKs CanExecuteJavaScript
// first (a failure is int3 / ud2 at 0x5bc5e93), so it is only ever called
// after bool RenderFrameHostImpl::CanExecuteJavaScript(this) said yes, which
// it does for a WebUI page such as edge://blueprint.
inline constexpr uintptr_t RenderFrameHostImpl_ExecuteJavaScript = 0xf226390;
inline constexpr uintptr_t RenderFrameHostImpl_CanExecuteJavaScript = 0xf226356;
// BindStateBase::BindStateBase(this, polymorphic_invoke, destructor): refcount 1
// at +0, invoke at +8, destructor at +0x10, the default cancellation query at
// +0x18; a BindState's bound state starts at BINDSTATE_first_bound_argument.
inline constexpr uintptr_t BindStateBase_ctor = 0x1032520;
// The native find bar (docs/re/find-bar.md). FindBarView is the bar's content
// view; its text field's edits end in Find(this, const u16string_view*), and
// Enter and the arrow buttons in FindNext(this, bool reverse), which reads the
// text field itself. Both go on to FindTabHelper::StartFinding.
inline constexpr uintptr_t FindBarView_Find = 0xfd792ae;
inline constexpr uintptr_t FindBarView_FindNext = 0xfd790f0;
// bool HandleKeyEvent(this = the FindBarView's TextfieldController subobject,
// Textfield*, const ui::KeyEvent&): Enter starts the search itself (FindNext is
// inlined into it), so Enter needs its own hook.
inline constexpr uintptr_t FindBarView_HandleKeyEvent = 0xfd79780;
// void UpdateForResult(this, const FindNotificationDetails&, const
// std::u16string& findText): the "n/m" label and the buttons' enabled state.
inline constexpr uintptr_t FindBarView_UpdateForResult = 0xfd792f6;
// void EndFindSession(this, ?, bool): the bar is closing (Esc, the X, a click
// into the page); FindBarView::EndFindSession ends in it.
inline constexpr uintptr_t FindBarController_EndFindSession = 0x101d64ec;
// Copilot's side panel, the path the page's "Ask Copilot" menu uses.
// edge_copilot::utils::SendPageContextualPromptToChatImpl(
// BrowserWindowInterface* browser, const std::string& pageText, <unused>,
// const std::string& prompt, const std::string& account, bool): builds an
// AskCopilotRequest (the prompt, plus the page text as a "text" attachment) and
// dispatches it to the side panel, opening it. pageText must not be empty or it
// takes another path; an empty account skips the work-account branch. Not the
// public SendPageContextualPromptToChat: since 156 it empties a prompt that is
// not a short run of letters and digits (Edge's own menu passes a code there).
inline constexpr uintptr_t CopilotUtils_SendPageContextualPromptToChatImpl =
    0xf9c60d6;
// bool edge_copilot::utils::IsUndersideChatVisible(BrowserWindowInterface*):
// whether Copilot's side panel is open in that window.
inline constexpr uintptr_t CopilotUtils_IsUndersideChatVisible = 0x24f876d;
// void edge_copilot::utils::CloseUndersideChat(BrowserWindowInterface*, bool):
// closes the side panel, as the panel page's own close message does (it passes
// true: OnPostMessageClosePane).
inline constexpr uintptr_t CopilotUtils_CloseUndersideChat = 0xf9c5854;
// void edge_copilot::utils::FrontLoadSidePaneImmediate(
// base::WeakPtr<BrowserWindowInterface>): Edge's own preload of the side
// panel's chat. For the iframeless panel (no host manager) it asks the window's
// EdgeSidePane for FrontLoadSidePane(the underside chat's HubContentID, empty
// HubUrlParams), which creates the chat's WebContents (SidePaneContentManager::
// MaybeCreateSidePaneView) and loads it without showing the panel. The WeakPtr
// (16 bytes) is passed by address and destroyed by the callee. Its caller
// FrontLoadUndersideChatForImmediateUse first asks IsFrontLoadPossible (memory,
// efficiency mode, prefs), which we skip. [infer from its disassembly; run]
inline constexpr uintptr_t CopilotUtils_FrontLoadSidePaneImmediate = 0xf9c5a17;
// base::WeakPtr<BrowserWindowInterface> GetWeakPtr(this = the browser BrowserOf
// returns, WeakPtr* out): what IframelessPromptDispatcher binds the browser
// with (the PDB names it Browser::GetWeakPtr).
inline constexpr uintptr_t Browser_GetWeakPtr = 0x2bfbed0;
// The request the side panel's chat page is sent, and the function that delivers
// it with no panel UI: IframelessPromptDispatcher::DispatchAskCopilotToDocument(
// RenderFrameHost* chatFrame, const AskCopilotRequest&) checks the frame is
// live and active and the request has a prompt and a type, then raises the
// extension event OnAskCopilot in that document. SendPageContextualPromptToChat
// builds the request with exactly these calls. [infer from its disassembly; run]
// AskCopilotRequest::AskCopilotRequest(this) / ~AskCopilotRequest(this)
inline constexpr uintptr_t AskCopilotRequest_ctor = 0x10783de2;
inline constexpr uintptr_t AskCopilotRequest_dtor = 0x10783e6a;
// std::string::operator=(std::string& dest, const std::string& source)
inline constexpr uintptr_t StdString_assign = 0x1041376;
// std::optional<std::string>::operator=(optional&, const std::string&)
inline constexpr uintptr_t OptionalString_assignString = 0x25fe8f2;
// std::optional<std::string>::operator=(optional&, const char (&)[1])
inline constexpr uintptr_t OptionalString_assignEmpty = 0xec100e4;
inline constexpr uintptr_t
    IframelessPromptDispatcher_DispatchAskCopilotToDocument = 0xf9c7b6a;
// static content::WebContentsImpl::GetAllWebContents(out): hidden return pointer
// in rcx. What it fills is not a begin/end vector: its first word points at the
// WebContents pointers and its second is their count. The panel is the one whose
// URL is edge://discover-chat-v2/ (the "iframeless" panel has no host manager:
// CopilotSidePanelController::GetHostManagerForBrowser answers null for it).
inline constexpr uintptr_t WebContentsImpl_GetAllWebContents = 0x2543176;
// views::Textfield::GetText(this, std::u16string_view* out): fills `out`.
inline constexpr uintptr_t Textfield_GetText = 0x1057806;
// The bar's options (the "..." button): an inline FindOptionsControlView, a
// column of FindInPageOptionToggleViews (Match case, Whole word, Match
// diacritics), each a title label and an EdgeToggleButton. See
// docs/re/find-bar.md.
// void EdgeMaybeAddFindOptionsView(this = FindBarView, bool): builds the options
// view the first time the bar needs it.
inline constexpr uintptr_t FindBarView_EdgeMaybeAddFindOptionsView = 0xfd79ed4;
// void EdgeToggleFindOptions(this = FindBarView, ...): shows or hides the view.
inline constexpr uintptr_t FindBarView_EdgeToggleFindOptions = 0xfd79dec;
// void PreferredSizeChanged(this = FindBarView): the bar re-measures itself.
inline constexpr uintptr_t FindBarView_PreferredSizeChanged = 0xfd79a70;
// void AddFindInPageOptionChildView(this = FindOptionsControlView, int id, int
// width, FindBarHost*): builds toggle `id` at the end of the column (one per
// id; Edge builds 0..2 and its title text for any other id is empty).
inline constexpr uintptr_t FindOptionsControlView_AddFindInPageOptionChildView =
    0x10959d7a;
// void OnButtonToggled(this = FindInPageOptionToggleView): the toggle button's
// click callback; it flips Edge's own state for the id and re-runs the search.
inline constexpr uintptr_t FindInPageOptionToggleView_OnButtonToggled =
    0x1095a170;
// void EdgeOnActiveWebContentsChanged(this = FindInPageOptionToggleView): run
// for each switch when the bar is shown again (and on a tab change); it sets the
// switch from edge::GetFindInPageOptionToggleValue(the tab's find helper, id),
// which is false for any id but Edge's own, with no OnButtonToggled callback.
inline constexpr uintptr_t
    FindInPageOptionToggleView_EdgeOnActiveWebContentsChanged = 0x1095a460;
// bool views::EdgeToggleButton::GetIsOn(this) and void SetIsOn(this, bool).
inline constexpr uintptr_t EdgeToggleButton_GetIsOn = 0x103456da;
inline constexpr uintptr_t EdgeToggleButton_SetIsOn = 0x103456f6;
// void views::View::SetEnabled(this, bool).
inline constexpr uintptr_t View_SetEnabled = 0x115798c;
// void views::Label::SetText(this, const std::u16string_view*).
inline constexpr uintptr_t Label_SetText = 0x24b1eb0;
// views::Label::Label(this, const std::u16string_view* text, int text_context,
// int text_style, gfx::DirectionalityMode (5th, on the stack)): the overload
// FindBarMatchCountLabel's constructor calls (context 5, its own style, mode 0).
inline constexpr uintptr_t Label_ctor = 0x24b29c8;
// The vtable a plain views::Label has at +0 once constructed (read live off one
// Label_ctor built; the PDB names several Label vftables); a subclass such as
// FindBarMatchCountLabel has its own, so this names a bare Label.
inline constexpr uintptr_t Label_vftable = 0x12417f28;
// void views::Label::SetEnabledColor(this, ui::ColorVariant): the variant is 8
// bytes passed by value (a colour or a colour id, its index byte at +4); it
// lands in LABEL_requested_enabled_color.
inline constexpr uintptr_t Label_SetEnabledColor = 0x10684d0;
// void views::Label::SetFontList(this, const gfx::FontList&) and
// const gfx::FontList& views::Textfield::GetFontList(this) (its RenderText's).
inline constexpr uintptr_t Label_SetFontList = 0x2a885b0;
inline constexpr uintptr_t Textfield_GetFontList = 0x107faee;

// --- live tab hover preview (docs/re/live-preview.md) ---
// A hovered tab's card already shows a frame from Edge's own continuous tab
// capturer (BackgroundThumbnailVideoCapturer), and the card repaints every frame
// it receives; it looks frozen only because Edge stops the capturer after one
// good frame. Keeping the capturer alive while a hover card is open turns the
// still into live video, reusing Edge's pipeline (live_preview.h).
// void ThumbnailTabHelper::TabStateTracker::StopCapture(this): the driver's
// end-of-capture-session call (-> BackgroundThumbnailVideoCapturer::Stop). Not
// per-frame, idempotent; suppressing it keeps the already-running capturer going.
// Since 157 the driver only reaches it through its vtable slot: its own two
// callers carry a copy of its body (the four sites below).
inline constexpr uintptr_t ThumbnailTabHelper_TabStateTracker_StopCapture =
    0xf6c0710;
// void BackgroundThumbnailVideoCapturer::Stop(this). Also called by
// destructors, which must always reach it.
inline constexpr uintptr_t BackgroundThumbnailVideoCapturer_Stop = 0x28653ea;
// Where Stop returns to inside the driver's inlined copies of StopCapture
// (ThumbnailCaptureDriver::UpdateCaptureState, twice in its cold part, and
// OnCooldownEnded). Each is followed by the rest of that copy,
// off::INLINEDSTOP_tail.
inline constexpr uintptr_t
    ThumbnailCaptureDriver_UpdateCaptureState_stop_return = 0x28653be;
inline constexpr uintptr_t
    ThumbnailCaptureDriver_UpdateCaptureState_coldStop_return = 0x6737bf3;
inline constexpr uintptr_t
    ThumbnailCaptureDriver_UpdateCaptureState_coldStop2_return = 0x6737c8a;
inline constexpr uintptr_t ThumbnailCaptureDriver_OnCooldownEnded_stop_return =
    0x6737ecc;
// void TabHoverCardThumbnailObserver::Observe(this, ThumbnailImage*): a hover
// card's thumbnail subscription begins (once per hover / tab retarget) — the
// moment a preview is on screen and frames are wanted.
inline constexpr uintptr_t TabHoverCardThumbnailObserver_Observe = 0xf6bfc9e;
// void TabHoverCardController::OnCardClosing(this): the hover card's definitive
// teardown (once per close).
inline constexpr uintptr_t TabHoverCardController_OnCardClosing = 0xfec9468;
// bool base::i18n::IsRTL(): Edge's UI runs right to left (its locale, or the
// --force-ui-direction switch). Since 157 this is ICUIsRTL itself (156 had a
// bare `jmp` to it), which asks GetForcedTextDirection and then the default ICU
// locale; Views mirrors every tab by it.
inline constexpr uintptr_t kBaseI18nIsRtl = 0x104a5b0;
}  // namespace edgeplus::edge155::rva
