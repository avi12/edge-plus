// voice_engine.h — the speech engine Edge's controller hands the texts of our
// voices to, whoever owns them: the speaker, the way its reports come back to
// Edge, and Edge's own network code, through which the services are asked.
#pragma once
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include "core/log.h"
#include "edge/api/speech/tts_controller.h"
#include "edge/api/speech/utterance.h"
#include "edge/api/strings.h"
#include "edge/api/window/profile_kind.h"
#include "voices/edge/engine/chosen_voice.h"
#include "voices/edge/engine/service_set.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/engine/speech_report.h"
#include "voices/edge/engine/ui_thread_window.h"
#include "voices/edge/engine/speaker.h"
#include "voices/edge/engine/voices_folder.h"
#include "voices/edge/network/account_profile.h"
#include "voices/edge/network/network_bridge.h"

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
  void (*voicesChanged)();
  // Nobody is signed in to a service in a profile, or it is known who is.
  void (*accountsChanged)();
  // The same, seen as a text was to be read in one of its voices. `utterance` is
  // what Edge is speaking, valid for the call, or null.
  void (*signInEnded)(Service service, const void* utterance);
  // More is known of the voices in Edge's own list.
  void (*edgeVoicesChanged)();
  // The playback devices are known, or are others now.
  void (*outputsChanged)();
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
    if (!engine->network_.HasWindow()) {
      Log("[voices] Windows has no window to ask the services from");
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
        network_(
            [](void* engine, const NetworkEvent* event) {
              static_cast<VoiceEngine*>(engine)->speaker_.TakeNetworkEvent(
                  *event);
            },
            this),
        speaker_({.speech =
                      [this](const SpeechReport& report) {
                        Report(report);
                      },
                  .voices =
                      [this, news](VoicesNews told, Service service) {
                        window_.Post([this, news, told, service] {
                          Tell(news, told, service);
                        });
                      },
                  .edgeVoices =
                      [this, task = news.edgeVoicesChanged] {
                        window_.Post(task);
                      },
                  .outputs =
                      [this, task = news.outputsChanged] {
                        window_.Post(task);
                      }},
                 network_.Calls(), VoicesFolderPath()) {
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
    OpenSpeechSite(voice.service);
    const std::wstring text = edge::UtteranceText(utterance);
    if (!speaker_.Speak(ViewOf(utterance, text, voice))) {
      Refuse(utterance);
    }
  }

  void Preload(const void* utterance, const ChosenVoice& voice) {
    if (IsUnpickedAccountVoice(utterance, voice)) {
      return;
    }
    OpenSpeechSite(voice.service);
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

  // On the UI thread: nothing more is asked of the service's site, and what is
  // under way there ends. What one of its voices is saying does too; the others'
  // read on. Its list of voices is forgotten with it.
  void Retire(Service service) {
    if (speakingService_ == service) {
      EndSpeech();
    }
    network_.RetireSite(SiteOf(service));
    speaker_.EndVoices(service);
  }

  // On the UI thread: has the voices of `profile` read from the service, if they
  // aren't known. Lets its site be asked; the reading is done elsewhere.
  void ReadVoices(Service service, ProfileId profile) {
    network_.OpenSite(SiteOf(service));
    speaker_.ReadVoices(service, profile);
  }

  // On the UI thread: the same, for a page in `language`.
  void ReadVoicesIn(Service service, ProfileId profile,
                    std::wstring_view language) {
    network_.OpenSite(SiteOf(service));
    speaker_.ReadVoicesIn(service, profile, language);
  }

  // On the UI thread: has the service asked who is signed in to it in `profile`,
  // unless it said so a moment ago. Lets its site be asked.
  void ReadAccount(Service service, ProfileId profile) {
    network_.OpenSite(SiteOf(service));
    speaker_.ReadAccount(service, profile);
  }

  // A page at `address` is open in `profile`: one of Gemini tells which of the
  // user's Google accounts they switched to.
  void SeePage(ProfileId profile, std::string_view address) const {
    speaker_.SeePage(profile, address);
  }

  // Who is signed in to the services in `profile`, for the script in a voice box.
  [[nodiscard]] std::string SignedInAccounts(ProfileId profile) const {
    return speaker_.SignedInAccounts(profile);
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
  // isn't known. No site has to be open for it.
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
    // An InPrivate profile goes: what it says stops at once. The sign-in it spoke
    // with is its regular profile's, which other windows may be using.
    if (edge::IsPrivateProfile(browserContext)) {
      if (speakingPrivateContext_ == browserContext) {
        EndSpeech();
      }
      return;
    }
    const ProfileId profile = ProfileIdOf(browserContext);
    network_.EndProfile(profile);
    speaker_.ForgetVoices(profile);
  }

  // On the UI thread: silence, and no utterance that names this engine is left
  // with Edge. What remains can be destroyed on any thread.
  void Close() {
    EndSpeech();
    network_.Close();
    window_.Close();
  }

  // Runs `task` on the UI thread later, unless this is closed.
  void Post(UiThreadWindow::Task task) {
    window_.Post(std::move(task));
  }

  // Off the UI thread: runs `task` on it, unless this is closed.
  void RunOnUiThread(void (*task)()) {
    window_.Run(task);
  }

 private:
  // Any thread: Edge hears of it.
  void Report(const SpeechReport& report) {
    window_.Post([this, report] {
      LogChangeOfReader(report.event);
      edge::SendTtsEvent(controller_, report.utteranceId, TtsEventFor(report));
    });
  }

  void Tell(const EngineNews& news, VoicesNews told, Service service) const {
    switch (told) {
      case VoicesNews::kRead:
        news.voicesChanged();
        break;
      case VoicesNews::kSignedOut:
      case VoicesNews::kAccount:
        news.accountsChanged();
        break;
      case VoicesNews::kSignInEnded:
        news.signInEnded(service, SpokenUtterance());
        break;
    }
  }

  // What Edge is having read; null when there is nothing. A text that fails is
  // still the current one while its sign-in's end is told: that is posted first.
  [[nodiscard]] const void* SpokenUtterance() const {
    return controller_ ? edge::CurrentUtterance(controller_) : nullptr;
  }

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
    Report({.utteranceId = edge::UtteranceId(utterance),
            .event = SpeechEvent::kError,
            .charIndex = 0,
            .length = 0});
  }

  // Lets the site be asked that the service speaks through, if it does.
  void OpenSpeechSite(Service service) {
    if (const std::optional<Site> site = SpeechSiteOf(service)) {
      network_.OpenSite(*site);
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
            .profile = ProfileIdOf(edge::UtteranceBrowserContext(utterance))};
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
  network::NetworkBridge network_;
  // Last, so that it is gone, its threads with it, before what they report to.
  Speaker speaker_;
};

}  // namespace edgeplus::voices
