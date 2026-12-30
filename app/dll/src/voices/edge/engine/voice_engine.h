// voice_engine.h — the speech engine Edge's controller hands the texts of our
// voices to, whoever owns them: the speaker, the way its reports come back to
// Edge, and the hidden pages the services are asked through.
#pragma once
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include "core/log.h"
#include "edge/api/speech/tts_controller.h"
#include "edge/api/speech/utterance.h"
#include "edge/api/strings.h"
#include "edge/api/window/profile_kind.h"
#include "voices/edge/pages/edge_pages.h"
#include "voices/edge/pages/page_bridge.h"
#include "voices/edge/engine/chosen_voice.h"
#include "voices/edge/engine/service_set.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/engine/speech_report.h"
#include "voices/edge/engine/ui_thread_window.h"
#include "voices/edge/engine/speaker.h"
#include "voices/edge/engine/voices_folder.h"

namespace edgeplus::voices {

// What our utterances carry where an extension's id goes; no extension id has a
// dash in it.
inline constexpr std::string_view kEngineId = "edgeplus-voices";
static_assert(kEngineId.size() <= edge::kStdStringInlineCapacity);

[[nodiscard]] inline bool IsOurEngine(std::string_view engineId) {
  return engineId == kEngineId;
}

// What an engine runs on the UI thread as it hears of something.
struct EngineNews {
  // A service's voices were read.
  UiThreadWindow::Task voicesChanged;
  // A service has none for a profile: nobody is signed in to it there.
  UiThreadWindow::Task signedOut;
  // More is known of the voices in Edge's own list.
  UiThreadWindow::Task edgeVoicesChanged;
  // The playback devices are known, or are others now.
  UiThreadWindow::Task outputsChanged;
};

class VoiceEngine {
 public:
  // On the UI thread. `controller` is Edge's, one for the whole process; null
  // while no text has come yet (a service's voices are listed before the first),
  // and given with the first. Null when Windows has no window or no thread to
  // give.
  [[nodiscard]] static std::unique_ptr<VoiceEngine> Create(
      void* controller, const EngineNews& news) {
    auto engine = std::make_unique<VoiceEngine>(controller, news);
    const bool hasPages = engine->pages_ != nullptr;
    if (!hasPages) {
      return nullptr;
    }
    if (!engine->speaker_.CanSpeak()) {
      Log("[voices] Windows has no thread to speak with");
      return nullptr;
    }
    if (!engine->window_.IsOpen()) {
      Log("[voices] Windows has no window for the speech's reports");
      return nullptr;
    }
    return engine;
  }

  VoiceEngine(void* controller, const EngineNews& news)
      : controller_(controller),
        window_([this](const SpeechReport& report) {
          LogChangeOfReader(report.event);
          edge::SendTtsEvent(controller_, report.utteranceId,
                             TtsEventFor(report));
        }),
        pages_(service_pages::PageBridge::Create(
            [](void* engine, const ScriptAnswer* answer) {
              static_cast<VoiceEngine*>(engine)->speaker_.TakeAnswer(*answer);
            },
            this)),
        speaker_({.speech =
                      [this](const SpeechReport& report) {
                        window_.Post(report);
                      },
                  .voices =
                      [this, news](VoicesNews told) {
                        window_.PostTask(told == VoicesNews::kRead
                                             ? news.voicesChanged
                                             : news.signedOut);
                      },
                  .edgeVoices =
                      [this, task = news.edgeVoicesChanged] {
                        window_.PostTask(task);
                      },
                  .outputs =
                      [this, task = news.outputsChanged] {
                        window_.PostTask(task);
                      }},
                 &service_pages::PageBridge::AskFromRust, pages_.get(),
                 VoicesFolderPath()) {
  }

  // The controller of the text that is coming now.
  void UseController(void* controller) {
    controller_ = controller;
  }

  void Speak(const void* utterance, const ChosenVoice& voice) {
    speakingService_ = voice.service;
    if (IsUnpickedAccountVoice(utterance, voice)) {
      Refuse(utterance);
      return;
    }
    speakingPrivateContext_ = PrivateContextOf(utterance);
    OpenSpeechPage(voice.service);
    const std::wstring text = edge::UtteranceText(utterance);
    if (!speaker_.Speak(ViewOf(utterance, text, voice))) {
      Refuse(utterance);
    }
  }

  void Preload(const void* utterance, const ChosenVoice& voice) {
    if (IsUnpickedAccountVoice(utterance, voice)) {
      return;
    }
    OpenSpeechPage(voice.service);
    const std::wstring text = edge::UtteranceText(utterance);
    speaker_.Preload(ViewOf(utterance, text, voice));
  }

  void Stop() {
    speaker_.Stop();
  }
  void Pause() {
    speaker_.Pause();
  }
  void Resume() {
    speaker_.Resume();
  }

  // On the UI thread: nothing more is asked of the service's site, and our pages
  // of it are closed. What one of its voices is saying ends; the others' read
  // on. Its list of voices is forgotten with it.
  void Retire(Service service) {
    if (speakingService_ == service) {
      EndSpeech();
    }
    pages_->Retire(SiteOf(service));
    speaker_.EndVoices(service);
  }

  // On the UI thread: has the voices of `profile` read from the service, if they
  // aren't known. Lets its page be opened; the reading is done elsewhere.
  void ReadVoices(Service service, ProfileId profile) {
    pages_->Open(SiteOf(service));
    speaker_.ReadVoices(service, profile);
  }

  // On the UI thread: the same, for a page in `language`.
  void ReadVoicesIn(Service service, ProfileId profile,
                    std::wstring_view language) {
    pages_->Open(SiteOf(service));
    speaker_.ReadVoicesIn(service, profile, language);
  }

  // Whether the service said that nobody is signed in to it in `profile`.
  [[nodiscard]] bool IsSignedOut(Service service, ProfileId profile) const {
    return speaker_.IsSignedOut(service, profile);
  }

  // The entries of the service's voices for `profile`, as the prelude's table
  // takes them.
  [[nodiscard]] std::string VoiceTable(Service service,
                                       ProfileId profile) const {
    return speaker_.VoiceTable(service, profile);
  }

  // Has Microsoft asked what it says of the voices in Edge's own list, if that
  // isn't known. No page is needed for it.
  void ReadEdgeVoices() {
    speaker_.ReadEdgeVoices();
  }

  // What is known of them, as the script in the voice box takes it.
  [[nodiscard]] std::string EdgeVoiceDetails() const {
    return speaker_.EdgeVoiceDetails();
  }

  // The playback device in use, by the id Edge knows it by.
  [[nodiscard]] std::string AudioOutput() const {
    return speaker_.AudioOutput();
  }

  // It and the others there are, as the script in the voice box takes them.
  [[nodiscard]] std::string AudioOutputs() const {
    return speaker_.AudioOutputs();
  }

  // Our voices from the device `outputId` names on. Whether that is kept, too.
  [[nodiscard]] bool ChooseAudioOutput(std::wstring_view outputId) {
    return speaker_.ChooseAudioOutput(outputId);
  }

  // Whether they are heard from there, or from Windows' default device.
  void UseChosenAudioOutput(bool isUsed) {
    speaker_.UseChosenAudioOutput(isUsed);
  }

  // On the UI thread, as the profile `browserContext` is about to go.
  void EndProfile(const void* browserContext) {
    // An InPrivate profile goes: what it says stops at once. The page it spoke
    // through is its regular profile's, which other windows may be using.
    if (edge::IsPrivateProfile(browserContext)) {
      if (speakingPrivateContext_ == browserContext) {
        EndSpeech();
      }
      return;
    }
    const ProfileId profile = service_pages::ProfileIdOf(browserContext);
    pages_->EndProfile(profile);
    speaker_.ForgetVoices(profile);
  }

  // On the UI thread: silence, and no utterance that names this engine is left
  // with Edge. What remains can be destroyed on any thread.
  void Close() {
    EndSpeech();
    pages_->Close();
    window_.Close();
  }

  // Runs `task` on the UI thread later, unless this is closed.
  void Post(UiThreadWindow::Task task) {
    window_.PostTask(task);
  }

  // Off the UI thread: runs `task` on it, unless this is closed.
  void RunOnUiThread(UiThreadWindow::Task task) {
    window_.Run(task);
  }

 private:
  // Read Aloud pauses at it.
  void EndSpeech() {
    speaker_.Stop();
    speakingService_.reset();
    speakingPrivateContext_ = nullptr;
    if (!controller_) {
      return;
    }
    const void* utterance = edge::CurrentUtterance(controller_);
    const bool isOurs =
        utterance != nullptr && IsOurEngine(edge::UtteranceEngineId(utterance));
    if (isOurs) {
      edge::SendTtsEvent(controller_, edge::UtteranceId(utterance),
                         {.type = edge::TtsEventType::kInterrupted});
    }
  }

  // The text of an InPrivate window goes to an account only for a voice picked
  // in such a window (reader_script.h): a pick carried over from the regular
  // profile never sends text by itself.
  [[nodiscard]] static bool IsUnpickedAccountVoice(const void* utterance,
                                                   const ChosenVoice& voice) {
    const bool isAccountVoiceNotPicked =
        UsesAccount(voice.service) && !voice.isPrivatePick;
    return isAccountVoiceNotPicked &&
           edge::IsPrivateProfile(edge::UtteranceBrowserContext(utterance));
  }

  // The InPrivate browser context of an utterance for an account; null for
  // any other.
  [[nodiscard]] static const void* PrivateContextOf(const void* utterance) {
    const void* context = edge::UtteranceBrowserContext(utterance);
    return edge::IsPrivateProfile(context) ? context : nullptr;
  }

  // Ends the text unread: Edge's reader gives it to a Microsoft voice.
  void Refuse(const void* utterance) {
    window_.Post({.utteranceId = edge::UtteranceId(utterance),
                  .event = SpeechEvent::kError,
                  .charIndex = 0,
                  .length = 0});
  }

  // Lets the page be opened that the service speaks through, if it does.
  void OpenSpeechPage(Service service) {
    if (const std::optional<Site> site = SpeechSiteOf(service)) {
      pages_->Open(*site);
    }
  }

  [[nodiscard]] static UtteranceView ViewOf(const void* utterance,
                                            const std::wstring& text,
                                            const ChosenVoice& voice) {
    return {.text = text.data(),
            .textLength = text.size(),
            .service = voice.service,
            .voice = voice.voice.data(),
            .voiceLength = voice.voice.size(),
            .utteranceId = edge::UtteranceId(utterance),
            .rate = edge::UtteranceRate(utterance),
            .volume = edge::UtteranceVolume(utterance),
            .profile = service_pages::ProfileIdOf(
                edge::UtteranceBrowserContext(utterance))};
  }

  void LogChangeOfReader(SpeechEvent event) {
    const bool isSilent = event == SpeechEvent::kNoSound;
    if (isSilent) {
      Log("[voices] this computer can't play the speech, so reading pauses");
      return;
    }
    const bool isFailing = event == SpeechEvent::kError;
    const bool isReading = event == SpeechEvent::kStart;
    const bool hasFailed = failed_ == speakingService_;
    const bool isChange = hasFailed ? isReading : isFailing;
    const bool shouldLog = isChange && speakingService_.has_value();
    if (!shouldLog) {
      return;
    }
    failed_ = isFailing ? speakingService_ : std::nullopt;
    const std::string_view name = NameOf(*speakingService_);
    Log(isFailing ? "[voices] %.*s could not read, a Microsoft voice reads on"
                  : "[voices] %.*s reads again",
        static_cast<int>(name.size()), name.data());
  }

  void* controller_;
  // Whose voice got the last text, and who failed at its last one. UI thread
  // only.
  std::optional<Service> speakingService_;
  // The InPrivate profile the speaking text came from, only to be compared.
  const void* speakingPrivateContext_ = nullptr;
  std::optional<Service> failed_;
  UiThreadWindow window_;
  // Outlives the speaker, which asks it.
  std::unique_ptr<service_pages::PageBridge> pages_;
  // Last, so that it is gone, its threads with it, before what they report to.
  Speaker speaker_;
};

}  // namespace edgeplus::voices
