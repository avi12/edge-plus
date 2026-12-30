// voice_lists.h — the engine behind our voices, and what the open readers and voice
// boxes list by it: the voices of each service, the picked one, the accounts and
// the audio outputs. UI thread only.
#pragma once
#include <optional>
#include <string>
#include <vector>
#include "core/log.h"
#include "edge/api/speech/readers.h"
#include "edge/api/window/profile_kind.h"
#include "voices/edge/offered_services.h"
#include "voices/edge/engine/service_set.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/engine/voice_engine.h"
#include "voices/edge/engine/voices_folder.h"
#include "voices/edge/output/edge_voices_output.h"
#include "voices/edge/providers/provider_boxes.h"
#include "voices/edge/reader/reader_script.h"
#include "voices/edge/reader/speech_token.h"

namespace edgeplus::voices {

// Made at the first text for one of our voices, so until then there is no thread
// and no window. A bare pointer, owned here: when Edge ends the process, the
// engine's threads are gone before a destructor could wait for them.
inline constinit VoiceEngine* g_engine = nullptr;

// The services that the readers and voice boxes already open were last given.
// Nullopt at first: an earlier copy of this DLL may have left its scripts there.
inline constinit std::optional<ServiceSet> g_given;

// The engine, made when it is first needed: at the first text for one of our
// voices, or before that at the first list of voices that a service is asked
// for. Null when it can't be made.
inline VoiceEngine* EngineOrNew(void* controller);

// On the UI thread, as a reader or a voice box is about to list the voices of
// `offered`: has those of every profile that has a window read, and what Microsoft
// says of Edge's own, unless they are known or being read.
inline void ReadVoicesOf(const ServiceSet& offered) {
  VoiceEngine* engine = offered.IsEmpty() ? nullptr : EngineOrNew(nullptr);
  if (!engine) {
    return;
  }
  engine->ReadEdgeVoices();
  for (const Service service : ServicesOf(offered)) {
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
  const bool isGiven = !g_isGoingAway && g_given.has_value();
  if (!isGiven) {
    return;
  }
  const ServiceSet offered = *g_given;
  const int readerCount = edge::RunInReaders([&offered](const void* context) {
    return PreludeFor(offered, context);
  });
  Log("[voices] %s, in %d open reader frame(s)", reason, readerCount);
}

// Whether the service said that nobody is signed in to it in `profile`.
[[nodiscard]] inline bool IsSignedOut(Service service, ProfileId profile) {
  return g_engine != nullptr && g_engine->IsSignedOut(service, profile);
}

// The voice boxes show who is signed in now. A task for the engine's window, which
// any thread may post. The readers are not told of a sign-in that ended: one whose
// voice leaves its list pauses, and a Microsoft voice is just reading on there.
inline void ShowAccounts() {
  ShowAccountsInBoxes(IsSignedOut);
}

// A task for the engine's window, which any thread may post.
inline void ShowVoicesRead() {
  RefreshReaders("a service's voices read");
  ShowAccounts();
}

// The playback devices, as the script in a voice box takes them.
[[nodiscard]] inline std::string AudioOutputsLiteral() {
  const bool canList = g_engine != nullptr && CanChooseOutput();
  return canList ? g_engine->AudioOutputs() : std::string{kNoAudioOutputs};
}

// On the UI thread: the voice boxes list the providers of `offered`, with what is
// known by now of their accounts, of Microsoft's voices and of the playback
// devices.
inline void UpdateVoiceBoxes(const ServiceSet& offered) {
  UpdateProviderBoxes(
      {.offered = offered,
       .edgeVoiceDetails = g_engine ? g_engine->EdgeVoiceDetails()
                                    : std::string{kNoEdgeVoiceDetails},
       .outputs = AudioOutputsLiteral()},
      IsSignedOut);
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

inline VoiceEngine* EngineOrNew(void* controller) {
  if (!g_engine) {
    g_engine =
        VoiceEngine::Create(
            controller, {.voicesChanged = &ShowVoicesRead,
                         .signedOut = &ShowAccounts,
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

}  // namespace edgeplus::voices
