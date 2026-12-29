// online_voices.h — Google's, Claude's and ChatGPT's voices in Edge's own Read Aloud, each
// behind its own switch in the panel (docs/re/read-aloud-voices.md). Edge asks for its reader script; ours
// goes in front of it (reader_script.h), lists the voices there and marks every
// text for one of them. The controller's detours take the marked texts, and only
// those, to the engine (voice_engine.h). A marked text is never passed on: it
// names no voice Edge knows. When its service can't speak it, it ends as failed
// and our script gives it to a Microsoft voice (reader_speech.h); when this computer
// can't, or the voices are going away, it ends as interrupted.
//
// The switches are read from the config file as a script or a text comes, never
// cached: an Edge with no window left gets no config apply, and must not go on
// sending text after one went off. UI thread only, but for Remove and
// Release.
#pragma once
#include <windows.h>
#include <cstdint>
#include <memory>
#include <mutex>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>
#include "core/shared/config.h"
#include "core/safety/guard.h"
#include "core/log.h"
#include "edge/api/speech/readers.h"
#include "edge/api/speech/tts_controller.h"
#include "edge/api/speech/utterance.h"
#include "edge/api/strings.h"
#include "edge/api/window/profile_kind.h"
#include "edge/resolve/availability.h"
#include "voices/edge/reader/reader_script.h"
#include "voices/edge/reader/speech_token.h"
#include "voices/edge/script_note.h"
#include "voices/edge/engine/chosen_voice.h"
#include "voices/edge/engine/service_set.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/engine/speaker.h"
#include "voices/edge/engine/voice_engine.h"
#include "voices/edge/engine/voices_folder.h"
#include "voices/edge/output/edge_voices_output.h"
#include "voices/edge/providers/provider_boxes.h"

namespace edgeplus::voices {

// Made at the first text for one of our voices, so until then there is no thread
// and no window. A bare pointer, owned here: when Edge ends the process, the
// engine's threads are gone before a destructor could wait for them.
inline constinit VoiceEngine* g_engine = nullptr;

// The engines that are closed but not destroyed yet, handed from the UI thread
// to the DLL's own. An engine's threads may be waiting for a sound device that
// is slow to open, and the UI thread must not wait for them.
inline constinit std::mutex g_closedLock;
inline constinit std::vector<VoiceEngine*> g_closedEngines;
// Set when one was added; auto-reset, made and closed with the DLL's other
// events (dllmain.cpp).
inline constinit HANDLE g_engineClosedEvent = nullptr;

// Set before unload: from then on every marked text is refused.
inline constinit bool g_isGoingAway = false;

// The services whose voices the readers already open were last given. Nullopt at
// first: an earlier copy of this DLL may have left its script there.
inline constinit std::optional<ServiceSet> g_readersHave;
// Set once they were told that this copy goes.
inline constinit bool g_areReadersLeft = false;

// Whose switch is on. Claude's and ChatGPT's voices need all that Google's do,
// and more. Masked here, not only when the config is loaded: a feature may have
// stood down since.
[[nodiscard]] inline ServiceSet SwitchedOn(config::Wire wire) {
  const bool canList =
      availability::IsAvailable(edge155::signatures::Feature::kGoogleVoices) &&
      !ProcessToken().empty();
  if (!canList) {
    return {};
  }
  availability::Mask(&wire);
  return {.hasGoogle = wire.googleVoicesActive != 0,
          .hasClaude = wire.claudeVoicesActive != 0,
          .hasChatgpt = wire.chatgptVoicesActive != 0};
}

// As the config file says now.
[[nodiscard]] inline ServiceSet SwitchedOnNow() {
  config::Wire wire{};
  const bool isLoaded = config::LoadFromFile(&wire);
  return isLoaded ? SwitchedOn(wire) : ServiceSet{};
}

// Whose voices are listed and may get a text.
[[nodiscard]] inline ServiceSet Offered() {
  return g_isGoingAway ? ServiceSet{} : SwitchedOnNow();
}

// The engine, made when it is first needed: at the first text for one of our
// voices, or before that at the first list of voices that a service is asked
// for. Null when it can't be made.
inline VoiceEngine* EngineOrNew(void* controller);

// On the UI thread, as a reader is about to list the voices of `offered`: has
// those of every profile that has a window read from each service, and what
// Microsoft says of Edge's own, unless they are known or being read.
inline void ReadVoicesOf(const ServiceSet& offered) {
  VoiceEngine* engine = offered.IsEmpty() ? nullptr : EngineOrNew(nullptr);
  if (!engine) {
    return;
  }
  engine->ReadEdgeVoices();
  for (const Service service : kServices) {
    if (!offered.Contains(service)) {
      continue;
    }
    service_pages::ForEachShownProfile([engine, service](ProfileId profile) {
      engine->ReadVoices(service, profile);
    });
  }
}

// The voice last picked, as a literal of the reader's script; empty when none
// was. It is read from its file each time, which only a change of a reader does.
[[nodiscard]] inline std::string KeptPickLiteral() {
  std::string literal;
  const std::wstring folder = VoicesFolderPath();
  split_kept_voice(folder.data(), folder.size(), &KeepText, &literal);
  return literal;
}

// The script that lists `offered` in the readers of `browserContext`'s profile.
// Without a profile it has the voices that were read last.
[[nodiscard]] inline std::string PreludeFor(const ServiceSet& offered,
                                            const void* browserContext) {
  const ProfileId profile = service_pages::ProfileIdOf(browserContext);
  std::vector<std::string> tables;
  for (const Service service : kServices) {
    const bool canList = g_engine != nullptr && offered.Contains(service);
    if (canList) {
      tables.push_back(g_engine->VoiceTable(service, profile));
    }
  }
  return ReaderPrelude(ProcessToken(), tables,
                       edge::IsPrivateProfile(browserContext),
                       KeptPickLiteral());
}

// On the UI thread, as a voice box is shown: the readers of InPrivate windows
// are told they are one, which puts the account note in the names of the voices
// that use one. A pick made from then on is the window's own; a reader that was
// never told leaves the DLL to refuse the text of an account's voice.
inline void TellPrivateReaders() {
  const ServiceSet offered = Offered();
  if (offered.IsEmpty()) {
    return;
  }
  edge::RunInReaders([&offered](const void* context) {
    return edge::IsPrivateProfile(context) ? PreludeFor(offered, context)
                                           : std::string("void 0;");
  });
}

// On the UI thread: the readers get the lists and the picked voice as they are
// now.
inline void RefreshReaders(const char* reason) {
  const bool isListed = !g_isGoingAway && g_readersHave.has_value();
  if (!isListed) {
    return;
  }
  const ServiceSet offered = *g_readersHave;
  const int readerCount = edge::RunInReaders([&offered](const void* context) {
    return PreludeFor(offered, context);
  });
  Log("[voices] %s, in %d open reader frame(s)", reason, readerCount);
}

// A task for the engine's window, which any thread may post.
inline void RefreshReadersAfterVoices() {
  RefreshReaders("a service's voices read");
}

// The playback devices, as the script in a voice box takes them.
[[nodiscard]] inline std::string AudioOutputsLiteral() {
  const bool canList = g_engine != nullptr && CanChooseOutput();
  return canList ? g_engine->AudioOutputs() : std::string{kNoAudioOutputs};
}

// On the UI thread: the voice boxes list the providers of `offered`, with what is
// known by now of Microsoft's voices and of the playback devices.
inline void UpdateVoiceBoxes(const ServiceSet& offered) {
  UpdateProviderBoxes(
      {.offered = offered,
       .edgeVoiceDetails = g_engine ? g_engine->EdgeVoiceDetails()
                                    : std::string{kNoEdgeVoiceDetails},
       .outputs = AudioOutputsLiteral()});
}

// A task for the engine's window, which any thread may post.
inline void UpdateVoiceBoxesAfterEdgeVoices() {
  UpdateVoiceBoxes(Offered());
}

// On the UI thread: Edge's own voices are heard from the device ours are, or from
// where Edge has them while there are none of ours.
inline void RouteEdgeVoicesAsOurs() {
  const bool isDeviceOurs =
      g_engine != nullptr && !g_isGoingAway && CanChooseOutput();
  RouteEdgeVoices(isDeviceOurs ? g_engine->AudioOutput()
                               : std::string{edge::kDefaultOutputId});
}

// The same, and the voice boxes show it: another device was chosen, or came or
// went. A task for the engine's window, which any thread may post.
inline void UpdateAudioOutput() {
  RouteEdgeVoicesAsOurs();
  const bool canShow = g_engine != nullptr && CanChooseOutput();
  if (canShow) {
    ShowOutputsInBoxes(g_engine->AudioOutputs());
  }
}

// The device picked in a voice box, told by a marked preload.
inline void ChooseAudioOutput(const void* utterance) {
  if (!g_engine) {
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
      edge::IsRegularProfile(browserContext) && Offered().hasGoogle;
  VoiceEngine* engine = canAsk ? EngineOrNew(nullptr) : nullptr;
  if (engine) {
    engine->ReadVoicesIn(Service::kGoogle,
                         service_pages::ProfileIdOf(browserContext),
                         edge::UtteranceText(utterance));
  }
}

inline VoiceEngine* EngineOrNew(void* controller) {
  if (!g_engine) {
    g_engine =
        VoiceEngine::Create(
            controller, {.voicesChanged = &RefreshReadersAfterVoices,
                         .edgeVoicesChanged = &UpdateVoiceBoxesAfterEdgeVoices,
                         .outputsChanged = &UpdateAudioOutput})
            .release();
  }
  const bool hasEngineAndController =
      g_engine != nullptr && (controller != nullptr);
  if (hasEngineAndController) {
    g_engine->UseController(controller);
  }
  return g_engine;
}

// Puts our script in front of Edge's in the std::string at `script`. Empty stays
// empty: Edge found no reader to run then.
inline void AddPrelude(void* script) {
  const bool hasScript = !edge::LibcxxStringCharacters<char>(script).empty();
  if (!hasScript) {
    return;
  }
  const ServiceSet offered = Offered();
  if (offered.IsEmpty()) {
    return;
  }
  ReadVoicesOf(offered);
  edge::PrependToStdString(script, PreludeFor(offered, nullptr));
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
  const bool canSpeak = voice && Offered().Contains(voice->service);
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
    case ScriptNote::kLinkShown:
    case ScriptNote::kLinkHidden:
      FitVoiceBox(edge::UtteranceUtf8Text(utterance), Offered(),
                  note == ScriptNote::kLinkShown);
      break;
    case ScriptNote::kAudioOutput:
      ChooseAudioOutput(utterance);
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

// Silences the engine at once and leaves the rest to the DLL's own thread.
inline void RetireEngine() {
  g_engine->Close();
  {
    const std::scoped_lock lock(g_closedLock);
    g_closedEngines.push_back(std::exchange(g_engine, nullptr));
  }
  SetEvent(g_engineClosedEvent);
}

// On the DLL's own thread: waits for the threads of the closed engines.
inline void DestroyClosedEngines() {
  std::vector<VoiceEngine*> closed;
  {
    const std::scoped_lock lock(g_closedLock);
    closed.swap(g_closedEngines);
  }
  for (VoiceEngine* engine : closed) {
    const std::unique_ptr<VoiceEngine> owned{engine};
  }
}

// The panel's switches, on the readers already open; one opened later is given
// its script as Edge asks for it. A service whose switch went off is cut off
// first: what it was saying ends, and nothing more is asked of its site. The last
// list of its voices is deleted too, once nothing can write it.
inline void ApplyConfig(const config::Wire& wire) {
  const ServiceSet wanted = SwitchedOn(wire);
  const bool isUnchanged = g_readersHave == wanted;
  if (isUnchanged) {
    return;
  }
  g_readersHave = wanted;
  const std::wstring folder = VoicesFolderPath();
  for (const Service service : kServices) {
    if (wanted.Contains(service)) {
      continue;
    }
    if (g_engine) {
      g_engine->Retire(service);
    }
    split_remove_voices(folder.data(), folder.size(), service);
  }
  if (!wanted.IsEmpty()) {
    EngineOrNew(nullptr);
  }
  const int readerCount = edge::RunInReaders([&wanted](const void* context) {
    return wanted.IsEmpty() ? ReaderRemoveScript()
                            : PreludeFor(wanted, context);
  });
  Log("[voices] Google %s, Anthropic %s, OpenAI %s, in %d open reader frame(s)",
      wanted.hasGoogle ? "on" : "off", wanted.hasClaude ? "on" : "off",
      wanted.hasChatgpt ? "on" : "off", readerCount);
  UpdateVoiceBoxes(wanted);
  // Only for a Read Aloud that is open: the account is not asked otherwise.
  if (readerCount > 0) {
    ReadVoicesOf(wanted);
  }
  const bool shouldRetireEngine = g_engine != nullptr && wanted.IsEmpty();
  if (shouldRetireEngine) {
    RetireEngine();
  }
  RouteEdgeVoicesAsOurs();
}

// Before unload, on the UI thread, while the detours still refuse what is
// marked. With a switch on, the voices stay in the readers' lists but answer
// nothing: were they gone, Edge would pick a Microsoft voice and save it over
// the user's. The next copy of this DLL wakes them.
inline void TearDown() {
  if (g_isGoingAway) {
    return;
  }
  g_isGoingAway = true;
  const bool hasListedVoices = g_readersHave && !g_readersHave->IsEmpty();
  if (hasListedVoices) {
    g_areReadersLeft = true;
    guard::Run(
        edge155::signatures::Feature::kGoogleVoices, "voices going away", [] {
          const int readerCount = edge::RunInAllReaders(
              SwitchedOnNow().IsEmpty() ? ReaderRemoveScript()
                                        : ReaderSleepScript());
          Log("[voices] going away, from %d open reader frame(s)", readerCount);
          UpdateVoiceBoxes(ServiceSet{});
          RouteEdgeVoicesAsOurs();
        });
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
