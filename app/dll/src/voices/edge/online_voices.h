// online_voices.h — Google's, Claude's and ChatGPT's voices in Edge's own Read Aloud, each
// behind its own switch in the panel (docs/re/read-aloud-voices.md). Edge asks for its reader script; ours
// goes in front of it (reader_script.h), lists the voices there and marks every
// text for one of them. The controller's detours take the marked texts, and only
// those, to the engine (voice_engine.h). A marked text is never passed on: it
// names no voice Edge knows. When its service can't speak it, it ends as failed
// and our script gives it to a Microsoft voice (reader_speech.h); when this computer
// can't, or the voices are going away, it ends as interrupted. What is wanted
// is read each time (offered_services.h). UI thread only, but for Remove and
// Release.
#pragma once
#include <windows.h>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include "core/safety/guard.h"
#include "core/log.h"
#include "edge/api/speech/readers.h"
#include "edge/api/speech/tts_controller.h"
#include "edge/api/speech/utterance.h"
#include "edge/api/strings.h"
#include "edge/api/window/profile_kind.h"
#include "edge/resolve/availability.h"
#include "voices/edge/offered_services.h"
#include "voices/edge/script_note.h"
#include "voices/edge/voice_lists.h"
#include "voices/edge/wanted_services.h"
#include "voices/edge/engine/chosen_voice.h"
#include "voices/edge/engine/service_set.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/engine/voice_engine.h"
#include "voices/edge/engine/voices_folder.h"
#include "voices/edge/network/account_profile.h"
#include "voices/edge/output/edge_voices_output.h"
#include "voices/edge/providers/account_press.h"
#include "voices/edge/providers/provider_boxes.h"
#include "voices/edge/reader/reader_script.h"
#include "voices/edge/reader/speech_token.h"
#include "voices/edge/sign_in/sign_in_notice.h"

namespace edgeplus::voices {

// The device picked in a voice box, told by a marked preload. A box may tell it
// just as the switch goes off.
inline void ChooseAudioOutput(const void* utterance) {
  const bool canChoose = g_engine != nullptr && Wanted().hasOutputChoice;
  if (!canChoose) {
    return;
  }
  const bool isKept =
      g_engine->ChooseAudioOutput(edge::UtteranceText(utterance));
  Log("[voices] another audio output is chosen%s",
      isKept ? "" : ", but couldn't be kept");
  UpdateAudioOutput();
}

// The voice a reader's user picked, told by a marked preload. Only a profile of
// the user's own has it written down: InPrivate and Guest keep nothing.
inline void KeepPick(const void* utterance) {
  if (!edge::IsRegularProfile(edge::UtteranceBrowserContext(utterance))) {
    return;
  }
  const std::wstring folder = VoicesFolderPath();
  const std::wstring told = edge::UtteranceText(utterance);
  const bool isKept =
      split_keep_voice(folder.data(), folder.size(), told.data(), told.size());
  if (!isKept) {
    Log("[voices] the picked voice couldn't be kept");
    return;
  }
  RefreshReaders("the picked voice is kept");
}

// A page in a language that Google's voices are not listed for yet, told by a
// marked preload. Of an InPrivate or Guest window nobody is asked anything.
inline void ReadVoicesForPage(const void* utterance) {
  const void* browserContext = edge::UtteranceBrowserContext(utterance);
  const bool canAsk =
      edge::IsRegularProfile(browserContext) && Wanted().services.hasGoogle;
  VoiceEngine* engine = canAsk ? EngineOrNew(nullptr) : nullptr;
  if (engine) {
    engine->ReadVoicesIn(Service::kGoogle, ProfileIdOf(browserContext),
                         edge::UtteranceText(utterance));
  }
}

// Puts our script in front of Edge's in the std::string at `script`. Empty stays
// empty: Edge found no reader to run then.
inline void AddPrelude(void* script) {
  const bool hasScript = !edge::LibcxxStringCharacters<char>(script).empty();
  if (!hasScript) {
    return;
  }
  CatchUpWithSwitches();
  const ReadAloudChoice wanted = Wanted();
  ReadVoicesOf(wanted);
  if (!wanted.services.IsEmpty()) {
    edge::PrependToStdString(script, PreludeFor(wanted.services, nullptr));
  }
}

// Whether our script marked the utterance, for whatever voice.
[[nodiscard]] inline bool IsMarked(const void* utterance) {
  const std::string& token = ProcessToken();
  return !token.empty() &&
         edge::UtteranceLanguage(utterance).starts_with(token);
}

// The voice a marked utterance is to be spoken with, the engine being there;
// none when it can't be spoken.
[[nodiscard]] inline std::optional<ChosenVoice> ReadyVoiceOf(
    void* controller, const void* utterance) {
  const std::optional<ChosenVoice> voice =
      MarkedVoice(edge::UtteranceLanguage(utterance), ProcessToken());
  const bool canSpeak = voice && Wanted().services.Contains(voice->service);
  if (!canSpeak) {
    return std::nullopt;
  }
  return EngineOrNew(controller) ? voice : std::nullopt;
}

// Takes the marked utterance `owner` holds from Edge: it becomes the current
// one, and is spoken or ended at once. Ending it here is what SpeakNow itself
// does for an engine that sends no end event: the next one in line may follow
// before this returns.
inline void SpeakMarked(void* controller, void** owner) {
  void* utterance = *owner;
  edge::SetUtteranceEngineId(utterance, kEngineId);
  edge::SetCurrentUtterance(controller, owner);
  const std::optional<ChosenVoice> voice = ReadyVoiceOf(controller, utterance);
  if (voice) {
    g_engine->Speak(utterance, *voice);
    return;
  }
  Log("[voices] a text for one of our voices was refused");
  edge::SendTtsEvent(controller, edge::UtteranceId(utterance),
                     {.type = edge::TtsEventType::kInterrupted});
}

inline void TakeNote(ScriptNote note, const void* utterance) {
  switch (note) {
    case ScriptNote::kPick:
      KeepPick(utterance);
      break;
    case ScriptNote::kPageLanguage:
      ReadVoicesForPage(utterance);
      break;
    case ScriptNote::kBoxLayout:
      FitVoiceBox(edge::UtteranceUtf8Text(utterance), Wanted());
      break;
    case ScriptNote::kAudioOutput:
      ChooseAudioOutput(utterance);
      break;
    case ScriptNote::kConnect:
      TakeAccountPress(utterance, SiteSignInAddress);
      break;
    case ScriptNote::kSwitchAccount:
      TakeAccountPress(utterance, SiteSwitchAccountAddress);
      break;
  }
}

// The next block early: fetched, not spoken. The same text comes again.
inline void PreloadMarked(void* controller, void** owner) {
  const std::optional<ScriptNote> note =
      ScriptNoteOf(edge::UtteranceLanguage(*owner), ProcessToken());
  if (note) {
    TakeNote(*note, *owner);
    edge::DropUtterance(owner);
    return;
  }
  const std::optional<ChosenVoice> voice = ReadyVoiceOf(controller, *owner);
  if (voice) {
    g_engine->Preload(*owner, *voice);
  }
  edge::DropUtterance(owner);
}

// Set once the readers were told that this copy goes.
inline constinit bool g_areReadersLeft = false;

// With a service on, its voices stay in the readers' lists but answer nothing:
// were they gone, Edge would pick a Microsoft voice and save it over the
// user's. The next copy of this DLL wakes them.
inline void LeaveReaders() {
  g_areReadersLeft = true;
  const int readerCount = edge::RunInAllReaders(
      SwitchedOnNow().services.IsEmpty() ? ReaderRemoveScript()
                                         : ReaderSleepScript());
  Log("[voices] going away, from %d open reader frame(s)", readerCount);
}

// Before unload, on the UI thread, while the detours still refuse what is
// marked.
inline void TearDown() {
  if (g_isGoingAway) {
    return;
  }
  g_isGoingAway = true;
  const ReadAloudChoice given = g_given.value_or(ReadAloudChoice{});
  if (!given.IsEmpty()) {
    guard::Run(edge155::signatures::Feature::kGoogleVoices, "voices going away",
               [&given] {
                 if (!given.services.IsEmpty()) {
                   LeaveReaders();
                 }
                 UpdateVoiceBoxes(ReadAloudChoice{});
                 RouteEdgeVoicesAsOurs();
               });
    CloseSignInNotices();
  }
  if (g_engine) {
    g_engine->Close();
  }
}

// On the unload thread, before the hooks go: TearDown where no browser window
// was there to run it, then time for the readers to hear of it. A text one of
// them marked before that would be read by Windows once the hooks are off.
inline void Remove() {
  constexpr DWORD kReadersHearMilliseconds = 250;
  if (g_engine) {
    g_engine->RunOnUiThread(TearDown);
  }
  if (g_areReadersLeft) {
    Sleep(kReadersHearMilliseconds);
  }
}

// On the unload thread, the hooks off and no detour running.
inline void Release() {
  const std::unique_ptr<VoiceEngine> owned{std::exchange(g_engine, nullptr)};
  DestroyClosedEngines();
}

}  // namespace edgeplus::voices
