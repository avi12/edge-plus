// speaker.h — owns the speaker in Rust (app/dll/crates), which speaks texts with
// Google's, Claude's and ChatGPT's voices from inside Edge's browser process. A text goes
// to the owner of its voice, so only one the user picked may bring it here. No call waits for the
// network or for the sound.
#pragma once
#include <cstddef>
#include <exception>
#include <functional>
#include <memory>
#include <string>
#include <string_view>
#include <utility>
#include "core/log.h"
#include "edge/resolve/signatures/signatures.g.h"
#include "voices/edge/engine/speech_engine.g.h"

namespace edgeplus::voices {

// What is said of the voices in Edge's own list as long as nothing is known.
inline constexpr std::string_view kNoEdgeVoiceDetails = "{}";

// Keeps the text Rust hands over in the std::string at `context`.
inline void KeepText(void* context, const char* text, size_t length) noexcept {
  try {
    static_cast<std::string*>(context)->assign(text, length);
  } catch (const std::exception&) {
    Log("[voices] no room for a text of the speaker's");
  }
}

class Speaker {
 public:
  // Called on the speaker's own thread. Speak and Stop wait for a call that is
  // under way, so it has to return soon and must never wait for the thread those
  // come from. It may call the speaker itself, but not destroy it.
  using Listener = std::function<void(const SpeechReport& report)>;

  // Called on a thread of the voice lists' own: the voices of a profile are
  // known now. It must return soon and never wait for another thread: post.
  using VoicesListener = std::function<void(ProfileId profile)>;

  // The same, when more is known of the voices in Edge's own list.
  using EdgeVoicesListener = std::function<void()>;

  // `askPage` is called with `pages`, from any thread, until this is destroyed.
  // `voicesFolder` keeps the last list of each service's voices.
  Speaker(Listener listener, VoicesListener voicesListener,
          EdgeVoicesListener edgeVoicesListener, AskPage askPage, void* pages,
          std::wstring voicesFolder)
      : listener_(std::move(listener)),
        voicesListener_(std::move(voicesListener)),
        edgeVoicesListener_(std::move(edgeVoicesListener)),
        voicesFolder_(std::move(voicesFolder)) {
    constexpr std::string_view kEdgeVersion = edge155::signatures::kSignedBuild;
    split_set_log_callback(&LogLine);
    const SpeakerParts parts{.listener = &Tell,
                             .context = &listener_,
                             .askPage = askPage,
                             .pages = pages,
                             .voicesListener = &TellOfVoices,
                             .voicesContext = &voicesListener_,
                             .edgeVoicesListener = &TellOfEdgeVoices,
                             .edgeVoicesContext = &edgeVoicesListener_,
                             .edgeVersion = kEdgeVersion.data(),
                             .edgeVersionLength = kEdgeVersion.size(),
                             .dataFolder = voicesFolder_.data(),
                             .dataFolderLength = voicesFolder_.size()};
    handle_.reset(split_speaker_new(&parts));
  }
  ~Speaker() = default;
  Speaker(const Speaker&) = delete;
  Speaker& operator=(const Speaker&) = delete;
  Speaker(Speaker&&) = delete;
  Speaker& operator=(Speaker&&) = delete;

  // False when Windows had no thread to give; nothing else may be called then.
  [[nodiscard]] bool CanSpeak() const {
    return handle_ != nullptr;
  }

  // What became of a script that `askPage` took. Any thread; never waits.
  void TakeAnswer(const ScriptAnswer& answer) {
    split_speaker_take_answer(handle_.get(), &answer);
  }

  // Replaces what is being said. False when the service can have no such voice:
  // no report comes then.
  [[nodiscard]] bool Speak(const UtteranceView& utterance) {
    return split_speaker_speak(handle_.get(), &utterance);
  }

  // Fetches the start of a text that will be spoken later, once all of what is
  // being said has arrived.
  void Preload(const UtteranceView& utterance) {
    split_speaker_preload(handle_.get(), &utterance);
  }

  // Has the service's voices for `profile` read, unless they are known or being
  // read. Never waits; the voices listener hears when they are there.
  void ReadVoices(Service service, ProfileId profile) {
    split_speaker_read_voices(handle_.get(), service, profile);
  }

  // Has them read once more, those for `language` with them, unless the service
  // was asked for that language before.
  void ReadVoicesIn(Service service, ProfileId profile,
                    std::wstring_view language) {
    split_speaker_read_voices_in(handle_.get(), service, profile,
                                 language.data(), language.size());
  }

  void ForgetVoices(ProfileId profile) {
    split_speaker_forget_voices(handle_.get(), profile);
  }

  // Ends what is being read from the service and forgets its lists. Not from the
  // voices listener.
  void EndVoices(Service service) {
    split_speaker_end_voices(handle_.get(), service);
  }

  // The entries of the service's voices for `profile` as an array for the
  // prelude's table, in plain ASCII. As long as none of the profile's own are
  // known, those that were read last.
  [[nodiscard]] std::string VoiceTable(Service service,
                                       ProfileId profile) const {
    std::string table = "[]";
    split_voice_table(handle_.get(), service, profile, &KeepText, &table);
    return table;
  }

  // Has Microsoft asked what it says of the voices in Edge's own list, unless
  // that is known or being read. Never waits; the listener for it hears when
  // there is more.
  void ReadEdgeVoices() {
    split_speaker_read_edge_voices(handle_.get());
  }

  // What is known of them by now, by their names there: an object literal for the
  // script in the voice box, in plain ASCII.
  [[nodiscard]] std::string EdgeVoiceDetails() const {
    std::string details{kNoEdgeVoiceDetails};
    split_edge_voice_details(handle_.get(), &KeepText, &details);
    return details;
  }

  // After it returns, no report about what was being said comes any more.
  void Stop() {
    split_speaker_stop(handle_.get());
  }
  void Pause() {
    split_speaker_pause(handle_.get());
  }
  void Resume() {
    split_speaker_resume(handle_.get());
  }

 private:
  struct Free {
    // Silences it and waits for its threads.
    void operator()(SpeakerHandle* handle) const {
      split_speaker_free(handle);
    }
  };

  static void Tell(void* context, const SpeechReport* report) noexcept {
    (*static_cast<const Listener*>(context))(*report);
  }

  static void TellOfVoices(void* context, ProfileId profile) noexcept {
    (*static_cast<const VoicesListener*>(context))(profile);
  }

  static void TellOfEdgeVoices(void* context) noexcept {
    (*static_cast<const EdgeVoicesListener*>(context))();
  }

  static void LogLine(const char* line, size_t length) noexcept {
    Log("%.*s", static_cast<int>(length), line);
  }

  Listener listener_;
  VoicesListener voicesListener_;
  EdgeVoicesListener edgeVoicesListener_;
  std::wstring voicesFolder_;
  // Last, so that its threads are gone before the listener they call.
  std::unique_ptr<SpeakerHandle, Free> handle_;
};

}  // namespace edgeplus::voices
