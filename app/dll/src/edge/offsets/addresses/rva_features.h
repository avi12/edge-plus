// rva_features.h — protocol handlers, remote debugging, the browser assistant, page scripts, live preview, Google voices.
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
    0xff53c70;
// The bubble model's vftable. Its Done button is the dialog's accept callback,
// bound to the model's virtual at off::BubbleModel_OnDoneButtonClicked_slot
// (a `vcall'{56}` thunk); for this model that slot holds the base class's empty
// virtual below, so it is the one place that sees Done as distinct from every
// other way the bubble closes.
inline constexpr uintptr_t ContentSettingRPHBubbleModel_vftable = 0x11efffc0;
// The shared empty virtual (`ret`) the slot holds before we point it at ours.
inline constexpr uintptr_t ContentSettingBubbleModel_EmptyVirtual = 0xe774a20;
// void RegisterProtocolHandlerPermissionRequest::PermissionDecided(this,
// const Decision* decision): Edge's permission prompt (the user-gesture path).
// With a decision, 0 (Allow) accepts and EVERY other value ignores - including
// Edge's "Just this time", which Chromium's prompt never offers for handlers.
// No decision (the prompt dismissed) does nothing. Decision layout:
// off::PERMISSION_DECISION_*.
inline constexpr uintptr_t
    RegisterProtocolHandlerPermissionRequest_PermissionDecided = 0x107077f0;
// Lifting the blocks: once a handler is ignored, Edge drops every later request
// from it, so the icon never returns. While the feature turns on, the DLL
// lifts each one with Edge's own call (the bubble's Allow path makes it too).
// ProtocolHandlerRegistry* ProtocolHandlerRegistryFactory::GetForBrowserContext(
// BrowserContext*): the profile's registry (GetServiceForBrowserContext, create).
inline constexpr uintptr_t ProtocolHandlerRegistryFactory_GetForBrowserContext =
    0x2705762;
// void ProtocolHandlerRegistry::RemoveIgnoredHandler(this, const
// ProtocolHandler& handler, bool save): erases the handler from the user's
// ignored list and, unless policy also ignores it, from the live ignored list
// (off::RPH_REGISTRY_ignored_*), then notifies. `save` (Edge's addition; the
// bubble passes 1) writes the prefs. Its second erase compares against
// `handler` while shifting the very vector it erases from, so `handler` must
// be a copy, never an element of that list.
inline constexpr uintptr_t ProtocolHandlerRegistry_RemoveIgnoredHandler =
    0x10708234;
// ProtocolHandler::ProtocolHandler(this, const ProtocolHandler& other): the
// copy constructor (what vector<ProtocolHandler>'s copy, used by
// GetIgnoredHandlers, calls per element), not the by-field one.
inline constexpr uintptr_t ProtocolHandler_CopyConstructor = 0x2ad916c;
// ProtocolHandler::~ProtocolHandler(this): frees its strings and GURL.
inline constexpr uintptr_t ProtocolHandler_Destructor = 0x2a6a938;

// --- remote debugging prompt (docs/re/remote-debugging-prompt.md) ---
// void ChromeDevToolsManagerDelegate::AcceptDebugging(this,
// OnceCallback<void(AcceptConnectionResult)> callback): shows "Allow remote
// debugging?" and runs the callback with the button's answer. The callback
// arrives as a pointer to its one BindState pointer.
inline constexpr uintptr_t ChromeDevToolsManagerDelegate_AcceptDebugging =
    0x107f4430;
// The dialog's controller: its constructor(this, Browser*, callback) shows the
// dialog, and void Answer(this, AcceptConnectionResult), behind each button,
// runs the callback, closes the dialog and frees the controller.
inline constexpr uintptr_t DebuggingPrompt_Constructor = 0x10ca5fa2;
inline constexpr uintptr_t DebuggingPrompt_Answer = 0x10ca6008;
// Releases the BindState a callback holds (its destructor), given a pointer to
// that one pointer.
inline constexpr uintptr_t CallbackHolder_Release = 0x1073590;

// --- the browser assistant's toolbar button ---
// The button's vftables (one per base; EdgeCopilotToolbarLabelButton has
// multiple inheritance). A view is a chat button when its object+0 vptr is any
// of these, so the recognition does not depend on which base is primary.
inline constexpr uintptr_t CopilotButton_vftables[] = {
    0x123d2748, 0x122368a8, 0x11ffcf20, 0x11ffcf40, 0x11ffcf60, 0x11ffcf80,
    0x11ffcfc0, 0x11ffd010, 0x11ffd028, 0x11ffd040, 0x11ffd070, 0x11ffd120,
    0x11ffd140, 0x11ffd180, 0x11ffd198, 0x11ffd1b0, 0x11ffd1e0, 0x11ffd1f8};

// The vftable of an EdgeTab's view. One class serves both layouts: a row of the
// vertical tab list and a tab of the horizontal strip share it (found by
// tabrows::Dump), so only the tab's layout mode (EDGETAB_layout_controller)
// tells them apart.
inline constexpr uintptr_t EdgeTab_vftable = 0x1235c488;
// EdgeCopilotDropdownMenuButton: the chevron beside the chat pill (a sibling in
// EdgeCopilotToolbarSplitButtonContainer). Its constructor sets both its tooltip
// and its accessible name from the formatted string "$1 menu"; the vftables
// are matched like the chat button's.
inline constexpr uintptr_t CopilotDropdownButton_vftables[] = {
    0x123d21c8, 0x11ffca30, 0x11ffca50, 0x11ffca70, 0x11ffca90,
    0x11ffcad0, 0x11ffcb20, 0x11ffcb38, 0x11ffcb50, 0x11ffcb80,
    0x11ffcc30, 0x11ffcc50, 0x11ffcc90, 0x11ffcca8};
// void EdgeToolbarView::CreateDiscoverButtonIfNecessary(this = the toolbar's
// secondary base, EDGETOOLBAR_discoverBase into the toolbar): builds the chat
// button, inside a split-button container with its chevron when
// IsConsumerCopilotLabelButtonWithDropdownEnabled says so. It does not check
// for a button already built, and stores the new one in EDGETOOLBAR_chatButton.
inline constexpr uintptr_t EdgeToolbarView_CreateDiscoverButtonIfNecessary =
    0x2eda750;
// --- running a script in a page, and reading a tab ---
// RenderFrameHost* WebContentsImpl::GetPrimaryMainFrame(this): `mov rax,
// [rcx+0x968]; ret`, the one-line getter in the block that also holds
// GetController (158: it sat at +0x980 in 157, in the same block).
inline constexpr uintptr_t WebContentsImpl_GetPrimaryMainFrame = 0x11f5c20;
// WebContentsImpl::ForEachRenderFrameHost(this, FunctionRef<void(RenderFrameHost*)>*):
// every frame of a page, main frame first. A FunctionRef is {object, invoker}:
// the invoker is called (object, frame). RenderFrameHostImpl::GetLastCommittedURL
// (frame) is the frame's GURL.
inline constexpr uintptr_t WebContentsImpl_ForEachRenderFrameHost = 0x24fb7d0;
inline constexpr uintptr_t RenderFrameHostImpl_GetLastCommittedURL = 0x11f5370;
// const std::string& GURL::spec(this).
inline constexpr uintptr_t GURL_spec = 0x10760e4;
// bool RenderFrameHostImpl::IsRenderFrameLive(this): false for a discarded tab.
inline constexpr uintptr_t RenderFrameHostImpl_IsRenderFrameLive = 0x10802e0;
// void RenderFrameHostImpl::ExecuteJavaScriptInIsolatedWorld(this,
// const std::u16string*, JavaScriptResultCallback* (a OnceCallback<void(Value)>,
// moved from), int worldId). The main-world ExecuteJavaScript CHECKs
// CanExecuteJavaScript, which a web page fails, so this is the one to call.
// Since 159 one function again (158 split it into a hot stub and a cold body).
inline constexpr uintptr_t
    RenderFrameHostImpl_ExecuteJavaScriptInIsolatedWorld = 0xf185f90;
// void RenderFrameHostImpl::ExecuteJavaScript(this, const std::u16string*,
// JavaScriptResultCallback*): the page's own (main) world, the vtable slot just
// before the isolated one. It CHECKs CanExecuteJavaScript first (a failure is
// int3 / ud2), so it is only ever called
// after bool RenderFrameHostImpl::CanExecuteJavaScript(this) said yes, which
// it does for a WebUI page such as edge://blueprint.
inline constexpr uintptr_t RenderFrameHostImpl_ExecuteJavaScript = 0xf185f40;
inline constexpr uintptr_t RenderFrameHostImpl_CanExecuteJavaScript = 0xf185f06;
// BindStateBase::BindStateBase(this, polymorphic_invoke, destructor): refcount 1
// at +0, invoke at +8, destructor at +0x10, the default cancellation query at
// +0x18; a BindState's bound state starts at BINDSTATE_first_bound_argument.
inline constexpr uintptr_t BindStateBase_ctor = 0x1073a70;
// The native find bar (docs/re/find-bar.md). FindBarView is the bar's content
// view; its text field's edits end in Find(this, const u16string_view*), and
// Enter and the arrow buttons in FindNext(this, bool reverse), which reads the
// text field itself. Both go on to FindTabHelper::StartFinding.
inline constexpr uintptr_t FindBarView_Find = 0xfced84e;
inline constexpr uintptr_t FindBarView_FindNext = 0xfced690;
// bool HandleKeyEvent(this = the FindBarView's TextfieldController subobject,
// Textfield*, const ui::KeyEvent&): Enter starts the search itself (FindNext is
// inlined into it), so Enter needs its own hook.
inline constexpr uintptr_t FindBarView_HandleKeyEvent = 0xfcedd20;
// void UpdateForResult(this, const FindNotificationDetails&, const
// std::u16string& findText): the "n/m" label and the buttons' enabled state.
inline constexpr uintptr_t FindBarView_UpdateForResult = 0xfced896;
// void EndFindSession(this, ?, bool): the bar is closing (Esc, the X, a click
// into the page); FindBarView::EndFindSession ends in it.
inline constexpr uintptr_t FindBarController_EndFindSession = 0x10145a5c;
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
    0xf92c686;
// bool edge_copilot::utils::IsUndersideChatVisible(BrowserWindowInterface*):
// whether Copilot's side panel is open in that window.
inline constexpr uintptr_t CopilotUtils_IsUndersideChatVisible = 0x24740bd;
// void edge_copilot::utils::CloseUndersideChat(BrowserWindowInterface*, bool):
// closes the side panel, as the panel page's own close message does (it passes
// true: OnPostMessageClosePane).
inline constexpr uintptr_t CopilotUtils_CloseUndersideChat = 0xf92be04;
// void edge_copilot::utils::FrontLoadSidePaneImmediate(
// base::WeakPtr<BrowserWindowInterface>): Edge's own preload of the side
// panel's chat. For the iframeless panel (no host manager) it asks the window's
// EdgeSidePane for FrontLoadSidePane(the underside chat's HubContentID, empty
// HubUrlParams), which creates the chat's WebContents (SidePaneContentManager::
// MaybeCreateSidePaneView) and loads it without showing the panel. The WeakPtr
// (16 bytes) is passed by address and destroyed by the callee. Its caller
// FrontLoadUndersideChatForImmediateUse first asks IsFrontLoadPossible (memory,
// efficiency mode, prefs), which we skip. [infer from its disassembly; run]
inline constexpr uintptr_t CopilotUtils_FrontLoadSidePaneImmediate = 0xf92bfc7;
// base::WeakPtr<BrowserWindowInterface> GetWeakPtr(this = the browser BrowserOf
// returns, WeakPtr* out): what IframelessPromptDispatcher binds the browser
// with (the PDB names it Browser::GetWeakPtr).
inline constexpr uintptr_t Browser_GetWeakPtr = 0x294d650;
// The request the side panel's chat page is sent, and the function that delivers
// it with no panel UI: IframelessPromptDispatcher::DispatchAskCopilotToDocument(
// RenderFrameHost* chatFrame, const AskCopilotRequest&) checks the frame is
// live and active and the request has a prompt and a type, then raises the
// extension event OnAskCopilot in that document. SendPageContextualPromptToChat
// builds the request with exactly these calls. [infer from its disassembly; run]
// AskCopilotRequest::AskCopilotRequest(this) / ~AskCopilotRequest(this)
inline constexpr uintptr_t AskCopilotRequest_ctor = 0x106edc34;
inline constexpr uintptr_t AskCopilotRequest_dtor = 0x106edcbc;
// std::string::operator=(std::string& dest, const std::string& source)
inline constexpr uintptr_t StdString_assign = 0x10f1d96;
// std::optional<std::string>::operator=(optional&, const std::string&)
inline constexpr uintptr_t OptionalString_assignString = 0x25ce382;
// std::optional<std::string>::operator=(optional&, const char (&)[1])
inline constexpr uintptr_t OptionalString_assignEmpty = 0xeb4c104;
inline constexpr uintptr_t
    IframelessPromptDispatcher_DispatchAskCopilotToDocument = 0xf92e11a;
// static content::WebContentsImpl::GetAllWebContents(out): hidden return pointer
// in rcx. What it fills is not a begin/end vector: its first word points at the
// WebContents pointers and its second is their count. The panel is the one whose
// URL is edge://discover-chat-v2/ (the "iframeless" panel has no host manager:
// CopilotSidePanelController::GetHostManagerForBrowser answers null for it).
inline constexpr uintptr_t WebContentsImpl_GetAllWebContents = 0x2568ef0;
// views::Textfield::GetText(this, std::u16string_view* out): fills `out`.
inline constexpr uintptr_t Textfield_GetText = 0x109c366;
// The bar's options (the "..." button): an inline FindOptionsControlView, a
// column of FindInPageOptionToggleViews (Match case, Whole word, Match
// diacritics), each a title label and an EdgeToggleButton. See
// docs/re/find-bar.md.
// void EdgeMaybeAddFindOptionsView(this = FindBarView, bool): builds the options
// view the first time the bar needs it.
inline constexpr uintptr_t FindBarView_EdgeMaybeAddFindOptionsView = 0xfcee474;
// void EdgeToggleFindOptions(this = FindBarView, ...): shows or hides the view.
inline constexpr uintptr_t FindBarView_EdgeToggleFindOptions = 0xfcee38c;
// void PreferredSizeChanged(this = FindBarView): the bar re-measures itself.
inline constexpr uintptr_t FindBarView_PreferredSizeChanged = 0xfcee010;
// void AddFindInPageOptionChildView(this = FindOptionsControlView, int id, int
// width, FindBarHost*): builds toggle `id` at the end of the column (one per
// id; Edge builds 0..2 and its title text for any other id is empty).
inline constexpr uintptr_t FindOptionsControlView_AddFindInPageOptionChildView =
    0x108c53ea;
// void OnButtonToggled(this = FindInPageOptionToggleView): the toggle button's
// click callback; it flips Edge's own state for the id and re-runs the search.
inline constexpr uintptr_t FindInPageOptionToggleView_OnButtonToggled =
    0x108c57e0;
// void EdgeOnActiveWebContentsChanged(this = FindInPageOptionToggleView): run
// for each switch when the bar is shown again (and on a tab change); it sets the
// switch from edge::GetFindInPageOptionToggleValue(the tab's find helper, id),
// which is false for any id but Edge's own, with no OnButtonToggled callback.
inline constexpr uintptr_t
    FindInPageOptionToggleView_EdgeOnActiveWebContentsChanged = 0x108c5ad0;
// bool views::EdgeToggleButton::GetIsOn(this) and void SetIsOn(this, bool).
inline constexpr uintptr_t EdgeToggleButton_GetIsOn = 0x102b740a;
inline constexpr uintptr_t EdgeToggleButton_SetIsOn = 0x102b7426;
// void views::View::SetEnabled(this, bool).
inline constexpr uintptr_t View_SetEnabled = 0x1191dca;
// void views::Label::SetText(this, const std::u16string_view*): the store,
// then Label's own accessible-name refresh (called only
// from Label code beside Label_ctor and using only View calls), so any Label.
inline constexpr uintptr_t Label_SetText = 0x24d6f60;
// views::Label::Label(this, const std::u16string_view* text, int text_context,
// int text_style, gfx::DirectionalityMode (5th, on the stack)): the overload
// FindBarMatchCountLabel's constructor calls (context 5, its own style, mode 0).
inline constexpr uintptr_t Label_ctor = 0x24d7a78;
// The vtable a plain views::Label has at +0 once constructed (read live off one
// Label_ctor built; the PDB names several Label vftables); a subclass such as
// FindBarMatchCountLabel has its own, so this names a bare Label.
inline constexpr uintptr_t Label_vftable = 0x123bc688;
// void views::Label::SetEnabledColor(this, ui::ColorVariant): the variant is 8
// bytes passed by value (a colour or a colour id, its index byte at +4); it
// lands in LABEL_requested_enabled_color.
inline constexpr uintptr_t Label_SetEnabledColor = 0x10afb80;
// void views::Label::SetFontList(this, const gfx::FontList&) and
// const gfx::FontList& views::Textfield::GetFontList(this) (its RenderText's).
inline constexpr uintptr_t Label_SetFontList = 0x2a7e660;
inline constexpr uintptr_t Textfield_GetFontList = 0x10c57ee;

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
    0xf626d20;
// void BackgroundThumbnailVideoCapturer::Stop(this). Also called by
// destructors, which must always reach it.
inline constexpr uintptr_t BackgroundThumbnailVideoCapturer_Stop = 0x2869e5a;
// Where Stop returns to inside the driver's inlined copies of StopCapture
// (ThumbnailCaptureDriver::UpdateCaptureState, twice in its cold part, and
// OnCooldownEnded). Each is followed by the rest of that copy,
// off::INLINEDSTOP_tail.
inline constexpr uintptr_t
    ThumbnailCaptureDriver_UpdateCaptureState_stop_return = 0x2869e2e;
inline constexpr uintptr_t
    ThumbnailCaptureDriver_UpdateCaptureState_coldStop_return = 0x66c16bd;
inline constexpr uintptr_t
    ThumbnailCaptureDriver_UpdateCaptureState_coldStop2_return = 0x66c1754;
inline constexpr uintptr_t ThumbnailCaptureDriver_OnCooldownEnded_stop_return =
    0x66c1996;
// void TabHoverCardThumbnailObserver::Observe(this, ThumbnailImage*): a hover
// card's thumbnail subscription begins (once per hover / tab retarget) — the
// moment a preview is on screen and frames are wanted.
inline constexpr uintptr_t TabHoverCardThumbnailObserver_Observe = 0xf6262ae;
// void TabHoverCardController::OnCardClosing(this): the hover card's definitive
// teardown (once per close).
inline constexpr uintptr_t TabHoverCardController_OnCardClosing = 0xfe3f0d8;
// bool base::i18n::IsRTL(): Edge's UI runs right to left (its locale, or the
// --force-ui-direction switch). Since 157 this is ICUIsRTL itself (156 had a
// bare `jmp` to it), which asks GetForcedTextDirection and then the default ICU
// locale; Views mirrors every tab by it.
inline constexpr uintptr_t kBaseI18nIsRtl = 0x108d630;
// --- a hidden page of our own (docs/re/read-aloud-voices.md) ---
// CreateParams::CreateParams(this, content::BrowserContext*, const
// base::Location&), and its dtor.
inline constexpr uintptr_t WebContents_CreateParams_ctor = 0xec875d8;
inline constexpr uintptr_t WebContents_CreateParams_dtor = 0x3010f0c;
// static std::unique_ptr<WebContents> content::WebContents::Create(const
// CreateParams&): hidden return pointer in rcx.
inline constexpr uintptr_t WebContents_Create = 0x2b8276c;
// void* content::WebContentsImpl::~WebContentsImpl(this, 1), the deleting one.
inline constexpr uintptr_t WebContentsImpl_deleting_dtor = 0x2b9dc30;
// void Profile::MaybeSendDestroyedNotification(this): tells who watches the
// profile that it goes, once (bool at +0x55), before anything of it is gone.
// Every way a profile ends comes through here, also an InPrivate one and Edge
// quitting.
inline constexpr uintptr_t Profile_MaybeSendDestroyedNotification = 0x2d75f90;
// bool Profile::IsIncognitoProfile(this): an InPrivate window's profile (browser
// profile type 1; a Guest session is type 2 and a regular one 0). Static, no
// virtual call.
inline constexpr uintptr_t Profile_IsIncognitoProfile = 0x107cedc;
// bool Profile::IsRegularProfile(this): browser profile type 0.
inline constexpr uintptr_t Profile_IsRegularProfile = 0x107399e;
// --- online voices in Read Aloud (docs/re/read-aloud-voices.md) ---
// std::string* edge::learning_tools::GetReadAloudWebScript(std::string* out),
// and the ones for a PDF and for the reading view: Read Aloud's script for each
// kind of page, asked of learning_tools.dll every time it is injected. The three
// are byte-alike but for the name they look up there ('GetWebReadAloudScript',
// 'GetPdfReadAloudScript', 'GetReadingViewLearningToolsScript').
inline constexpr uintptr_t LearningTools_GetReadAloudWebScript = 0xf37746a;
inline constexpr uintptr_t LearningTools_GetReadAloudPdfScript = 0xf377494;
inline constexpr uintptr_t LearningTools_GetReadingViewScript = 0xf377563;
// void TtsControllerImpl::SpeakNow(this, std::unique_ptr<TtsUtterance>*): hands
// one utterance to the engine of its voice; owns it (leaves the pointer null).
inline constexpr uintptr_t TtsControllerImpl_SpeakNow = 0xf1c9628;
// void TtsControllerImpl::Preload(this, std::unique_ptr<TtsUtterance>*): Edge's
// own addition, the next block early. Reached only through the vtable (+0x30).
inline constexpr uintptr_t TtsControllerImpl_Preload = 0xf1c9690;
// void TtsControllerImpl::SetCurrentUtterance(this,
// std::unique_ptr<TtsUtterance>*): moves it in and starts watching its tab.
inline constexpr uintptr_t TtsControllerImpl_SetCurrentUtterance = 0xf1c95a0;
// void TtsControllerImpl::OnTtsEvent(this, int utteranceId, TtsEventType, int
// charIndex, int length, const std::string& message). UI thread only; a type of
// 10 or more is a CHECK. An id other than the current utterance's is ignored.
inline constexpr uintptr_t TtsControllerImpl_OnTtsEvent = 0xf1c99f0;
// void TtsExtensionEngine::Stop / Pause / Resume(this, BrowserContext*, const
// std::string& engineId): the bodies the controller calls directly, past the
// engine's vtable. The BrowserContext can be null. Pause and Resume are
// byte-alike but for the event they name ('ttsEngine.onPause' / '.onResume').
inline constexpr uintptr_t TtsExtensionEngine_Stop = 0x1012e8b0;
inline constexpr uintptr_t TtsExtensionEngine_Pause = 0x1012e960;
inline constexpr uintptr_t TtsExtensionEngine_Resume = 0x1012ea80;
// Reaching a reader that is already open, whatever tab it is in:
// SupportsUserData::Data* SupportsUserData::GetUserData(this, const void* key),
// and the key of a page's LearningToolsHelper, which holds its
// ReadAloudManagerImpl once something was read there.
inline constexpr uintptr_t SupportsUserData_GetUserData = 0x1073830;
inline constexpr uintptr_t LearningToolsHelper_userDataKey = 0x13325d94;
// RenderFrameHost* WebContentsHelperImpl::GetRenderFrameHostToUse(this): the
// frame Edge's script runs in for a PDF (the viewer's) and the reading view.
inline constexpr uintptr_t WebContentsHelperImpl_GetRenderFrameHostToUse =
    0x10d65260;
// --- the voice box of Read Aloud (docs/re/read-aloud-voices.md) ---
// void ReadAloudUI::CreateReadAloudPageHandler(this, PendingRemote, PendingReceiver):
// what the bar's page and the box's each ask for once, when their elements are
// made.
inline constexpr uintptr_t ReadAloudUI_CreateReadAloudPageHandler = 0xfc22030;
// void ReadAloudSettingsBubbleView::CreateAndShow...(this, gfx::Rect& bounds,
// BubbleDialogDelegateView** out, OnceClosure&&, OnceClosure&&): shows the box,
// every time, at `bounds`: the page's own, in DIPs on the screen. It widens them by the
// border and the shadow.
inline constexpr uintptr_t ReadAloudSettingsBubbleView_CreateAndShow =
    0xfcfeb90;
// int GetLayoutConstant(LayoutConstant).
inline constexpr uintptr_t GetLayoutConstant = 0x108b6d3;
// static Widget* views::Widget::GetWidgetForNativeWindow(aura::Window*): null for
// null and for a window without one.
inline constexpr uintptr_t Widget_GetWidgetForNativeWindow = 0x1155ed8;
// gfx::Rect Widget::GetWindowBoundsInScreen(this, hidden return pointer), and
// void Widget::SetBounds(this, const gfx::Rect&): both in DIPs.
inline constexpr uintptr_t Widget_GetWindowBoundsInScreen = 0x2bdc10e;
inline constexpr uintptr_t Widget_SetBounds = 0x25d9678;
// The vftable (offset 0) of the box's view.
inline constexpr uintptr_t ReadAloudSettingsBubbleView_vftable = 0x12342388;
// --- what Edge's own voices are heard from (docs/re/read-aloud-voices.md) ---
// void RenderFrameHostImpl::CreateAudioOutputStreamFactory(this,
// PendingReceiver<RendererAudioOutputStreamFactory>): the UI thread, once a frame
// wants its first sound, before it has a stream.
inline constexpr uintptr_t RenderFrameHostImpl_CreateAudioOutputStreamFactory =
    0x26fa286;
// GlobalRenderFrameHostToken RenderFrameHostImpl::GetGlobalFrameToken(this, hidden
// return pointer).
inline constexpr uintptr_t RenderFrameHostImpl_GetGlobalFrameToken = 0x11ee0e0;
// static PreferredAudioOutputDeviceManager*
// MediaStreamManager::GetPreferredOutputManagerInstance(): the IO thread only,
// where it finds it by the thread. Null when Edge made none.
inline constexpr uintptr_t
    MediaStreamManager_GetPreferredOutputManagerInstance = 0x162cdce;
// void PreferredAudioOutputDeviceManagerImpl::SetPreferredSinkId(this, const
// GlobalRenderFrameHostToken& main frame, const std::string& device id,
// OnceCallback<void(OutputDeviceStatus)>): copies the id and moves the streams the
// page has. "default" is Windows' default device again.
inline constexpr uintptr_t PreferredAudioOutputs_SetPreferredSinkId = 0xf175720;
// static scoped_refptr<SingleThreadTaskRunner>
// BrowserThread::GetTaskRunnerForThread(hidden return pointer, BrowserThread::ID).
inline constexpr uintptr_t BrowserThread_GetTaskRunnerForThread = 0x29a185a;
// bool base::TaskRunner::PostTask(this, const base::Location&, OnceClosure).
inline constexpr uintptr_t TaskRunner_PostTask = 0x2a9650;
// void TtsPlatformImplBackgroundWorker::ProcessSpeech(this, int utterance id, const
// std::string&, const std::string& voice name, const UtteranceContinuousParameters&,
// OnceCallback<void(bool)>, const std::string& text): Windows' own voices (SAPI), on
// the thread that has their speech object.
inline constexpr uintptr_t TtsBackgroundWorker_ProcessSpeech = 0xf21dec0;
}  // namespace edgeplus::edge155::rva
