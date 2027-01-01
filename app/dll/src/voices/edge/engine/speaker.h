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
// The accounts that are known as long as there is no engine.
inline constexpr std::string_view kNoAccounts = "{}";
// The list of playback devices of a voice box without one.
inline constexpr std::string_view kNoAudioOutputs = "null";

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

  // Told of a profile's voices of `service`, on a thread of the voice lists' own
  // or the speaker's. It must return soon and never wait for another thread: post.
  using VoicesListener = std::function<void(VoicesNews news, Service service)>;

  // The same, when something else changed.
  using ChangeListener = std::function<void()>;

  struct Listeners {
    Listener speech;
    VoicesListener voices;
    // More is known of the voices in Edge's own list.
    ChangeListener edgeVoices;
    // The playback devices are known, or are others now.
    ChangeListener outputs;
  };

  // `network` is called from any thread, until this is destroyed. `voicesFolder`
  // keeps the last list of each service's voices and the chosen playback device.
  Speaker(Listeners listeners, const NetworkCalls& network,
          std::wstring voicesFolder)
      : listeners_(std::move(listeners)),
        voicesFolder_(std::move(voicesFolder)) {
    constexpr std::string_view kEdgeVersion = edge155::signatures::kSignedBuild;
    split_set_log_callback(&LogLine);
    const SpeakerParts parts{.listener = &Tell,
                             .context = &listeners_.speech,
                             .network = &network,
                             .voicesListener = &TellOfVoices,
                             .voicesContext = &listeners_.voices,
                             .edgeVoicesListener = &TellOfChange,
                             .edgeVoicesContext = &listeners_.edgeVoices,
                             .outputsListener = &TellOfChange,
                             .outputsContext = &listeners_.outputs,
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

  // What became of something that was asked through `network`. On the UI thread;
  // never waits.
  void TakeNetworkEvent(const NetworkEvent& event) {
    split_speaker_take_network_event(handle_.get(), &event);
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
  // read. An account's are read anew now and then: the user may be somebody else
  // there by now. Never waits; the voices listener hears when they are there.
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

  // Whether the service said that nobody is signed in to it in `profile`.
  void SeePage(ProfileId profile, std::string_view address) const {
    split_speaker_see_page(handle_.get(), profile, address.data(),
                           address.size());
  }
  [[nodiscard]] bool IsSignedOut(Service service, ProfileId profile) const {
    return split_is_signed_out(handle_.get(), service, profile);
  }

  // Has the service asked who is signed in to it in `profile`, unless it said so a
  // moment ago. Never waits; the voices listener hears when that is known or
  // somebody else.
  void ReadAccount(Service service, ProfileId profile) {
    split_speaker_read_account(handle_.get(), service, profile);
  }

  // Who is signed in to the services in `profile`: an object literal for the script
  // in the voice box, in plain ASCII. Never to be logged or kept.
  [[nodiscard]] std::string SignedInAccounts(ProfileId profile) const {
    std::string accounts{kNoAccounts};
    split_signed_in_accounts(handle_.get(), profile, &KeepText, &accounts);
    return accounts;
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

  // The id of the playback device that speech goes to, as Edge knows it.
  [[nodiscard]] std::string AudioOutput() const {
    std::string output;
    split_audio_output(handle_.get(), &KeepText, &output);
    return output;
  }

  // It and all the others there are: a literal for the script in the voice box, in
  // plain ASCII.
  [[nodiscard]] std::string AudioOutputs() const {
    std::string outputs{kNoAudioOutputs};
    split_audio_output_list(handle_.get(), &KeepText, &outputs);
    return outputs;
  }

  // Has speech go to the device `outputId` names, also what is being said. Whether
  // it names one and is kept for the next time.
  [[nodiscard]] bool ChooseAudioOutput(std::wstring_view outputId) {
    return split_choose_audio_output(handle_.get(), outputId.data(),
                                     outputId.size());
  }

  // Whether speech goes to the chosen device, as it does until this is told, or
  // to Windows' default: also what is being said. The choice stays as it is.
  void UseChosenAudioOutput(bool isUsed) {
    split_use_chosen_audio_output(handle_.get(), isUsed);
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

  static void TellOfVoices(void* context, VoicesNews news,
                           Service service) noexcept {
    (*static_cast<const VoicesListener*>(context))(news, service);
  }

  static void TellOfChange(void* context) noexcept {
    (*static_cast<const ChangeListener*>(context))();
  }

  static void LogLine(const char* line, size_t length) noexcept {
    Log("%.*s", static_cast<int>(length), line);
  }

  Listeners listeners_;
  std::wstring voicesFolder_;
  // Last, so that its threads are gone before the listeners they call.
  std::unique_ptr<SpeakerHandle, Free> handle_;
};

}  // namespace edgeplus::voices
