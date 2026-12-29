// off_speech.h — struct field offsets: Edge's speech controller, an utterance
// and the page's Read Aloud (docs/re/read-aloud-voices.md).
#pragma once
#include <cstddef>
#include <cstdint>

namespace edgeplus::edge155::off {
// --- OffTheRecordProfileImpl ---
// Profile* of the regular profile an InPrivate one belongs to: all that
// OffTheRecordProfileImpl::GetOriginalProfile (0xe8d8bf0) does is `mov rax,
// [rcx+0xf8]`. It outlives the InPrivate profile (Chromium destroys the
// off-the-record ones first). [static]
inline constexpr uintptr_t OFFTHERECORDPROFILE_original_profile = 0xf8;
// --- content::TtsControllerImpl ---
// The std::unique_ptr<TtsUtterance> being spoken; null while nothing is.
inline constexpr uintptr_t TTSCONTROLLER_current_utterance = 0xb8;
// --- content::TtsUtteranceImpl (0x188 bytes) ---
// Read here rather than through its getters, which are virtual and folded with
// thousands of others. The strings are std::string, UTF-8.
// content::BrowserContext*, null once its profile goes away.
inline constexpr uintptr_t TTSUTTERANCE_browser_context = 0x8;
inline constexpr uintptr_t TTSUTTERANCE_engine_id = 0x28;  // empty until spoken
inline constexpr uintptr_t TTSUTTERANCE_id = 0x44;         // int32
inline constexpr uintptr_t TTSUTTERANCE_text = 0x48;
inline constexpr uintptr_t TTSUTTERANCE_language = 0x118;
// Doubles; -1 is unset.
inline constexpr uintptr_t TTSUTTERANCE_rate = 0x130;
inline constexpr uintptr_t TTSUTTERANCE_volume = 0x140;
// bool: a final event came. Its destructor CHECKs it.
inline constexpr uintptr_t TTSUTTERANCE_finished = 0x184;
// void* ~TtsUtteranceImpl(this, 1), the deleting destructor.
inline constexpr uintptr_t TTSUTTERANCE_vtbl_destructor = 0x0;
// --- a page's Read Aloud ---
// content::WebContents: its base::SupportsUserData base.
inline constexpr uintptr_t WEBCONTENTS_user_data = 0x8;
// LearningToolsHelper: the std::unique_ptr<ReadAloudManager>, null until
// something was read in this page.
inline constexpr uintptr_t LEARNINGTOOLSHELPER_read_aloud_manager = 0x78;
// ReadAloudManagerImpl: its WebContentsHelperImpl*, and the kind of page as
// LearningToolsHelper::GetContentType names it (int32).
inline constexpr uintptr_t READALOUDMANAGER_helper = 0xd8;
inline constexpr uintptr_t READALOUDMANAGER_content_type = 0x140;
// The isolated world Edge's reader script runs in, on a web page and in a PDF
// (WebContentsHelperImpl::GetScriptInjector: `(contentType != 1) << 2`). In the
// reading view it is the page's main world. Create a remix uses the same one.
inline constexpr int kReadAloudWorldId = 4;
// --- the voice box of Read Aloud ---
// LayoutConstant: how high the box is. 0x24 is its width.
inline constexpr int LAYOUTCONSTANT_read_aloud_pane_height = 0x23;
// ReadAloudSettingsBubbleView: its views::WebView*, whose preferred size is the
// box's.
inline constexpr uintptr_t READALOUDBUBBLE_web_view = 0x838;
// content::WebContentsImpl: its WebContentsView*, and that one's vtable slot of
// aura::Window* GetTopLevelNativeWindow(this), null while the page is in no
// window.
inline constexpr uintptr_t WEBCONTENTS_view = 0xe8;
inline constexpr uintptr_t WEBCONTENTSVIEW_top_level_window_slot = 0x18;
// views::Widget: its RootView*, the top of its views.
inline constexpr uintptr_t WIDGET_root_view = 0x1a0;
// --- what Edge's own voices are heard from ---
// content::GlobalRenderFrameHostToken: an int32 process id and a 16-byte token.
inline constexpr size_t GLOBALFRAMETOKEN_size = 0x18;
// content::BrowserThread::ID of the IO thread.
inline constexpr int32_t BROWSERTHREAD_io = 1;
// TtsPlatformImplBackgroundWorker: its ISpVoice*, one for all of Windows' voices.
inline constexpr uintptr_t TTSWORKER_speech_object = 0x38;
// --- a hidden page of our own ---
// content::WebContents::CreateParams, by what its ctor fills (up to +0x150),
// and its bool that has the page start hidden, which a new background tab sets
// too (disposition 4, in the browser's Navigate).
inline constexpr size_t CREATEPARAMS_size = 0x158;
inline constexpr uintptr_t CREATEPARAMS_initially_hidden = 0xb0;
// base::Location: function, file, line and program counter.
inline constexpr size_t Location_size = 0x20;
}  // namespace edgeplus::edge155::off
