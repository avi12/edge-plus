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
#include "voices/edge/network/account_profile.h"
#include "voices/edge/output/edge_voices_output.h"
#include "voices/edge/providers/provider_boxes.h"
#include "voices/edge/reader/reader_script.h"
#include "voices/edge/reader/speech_token.h"
#include "voices/edge/sign_in/sign_in_notice.h"

namespace edgeplus::voices {

// Made once anything of ours is wanted in Read Aloud, so until then there is no
// thread and no window. A bare pointer, owned here: when Edge ends the process,
// the engine's threads are gone before a destructor could wait for them.
inline constinit VoiceEngine* g_engine = nullptr;

// What the readers and voice boxes already open were last given. Nullopt at
// first: an earlier copy of this DLL may have left its scripts there.
inline constinit std::optional<ReadAloudChoice> g_given;

// The engine, made when it is first needed. Null when it can't be made.
inline VoiceEngine* EngineOrNew(void* controller);

// On the UI thread, as a reader or a voice box is about to list the voices of
// `choice`: has those of every profile that has a window read, and what
// Microsoft says of Edge's own, unless they are known or being read. The list
// of audio outputs needs neither.
inline void ReadVoicesOf(const ReadAloudChoice& choice) {
  VoiceEngine* engine =
      choice.HasReaderScript() ? EngineOrNew(nullptr) : nullptr;
  if (!engine) {
    return;
  }
  engine->ReadEdgeVoices();
  for (const Service service : ServicesOf(choice.services)) {
    ForEachShownProfile([engine, service](ProfileId profile) {
      engine->ReadVoices(service, profile);
    });
  }
}

// On the UI thread, as a voice box is shown: has the services of `choice` asked who
// is signed in to them, in every profile that has a window, unless they said so
// a moment ago.
inline void ReadAccountsOf(const ReadAloudChoice& choice) {
  VoiceEngine* engine =
      choice.services.IsEmpty() ? nullptr : EngineOrNew(nullptr);
  if (!engine) {
    return;
  }
  if (choice.services.Contains(Service::kGoogle)) {
    ForEachRegularPage([engine](ProfileId profile, const std::string& address) {
      engine->SeePage(profile, address);
    });
  }
  for (const Service service : ServicesOf(choice.services)) {
    ForEachShownProfile([engine, service](ProfileId profile) {
      engine->ReadAccount(service, profile);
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

// The script that puts `choice` in the readers of `browserContext`'s profile.
// Without a profile it has the voices that were read last.
[[nodiscard]] inline std::string PreludeFor(const ReadAloudChoice& choice,
                                            const void* browserContext) {
  const ProfileId profile = ProfileIdOf(browserContext);
  std::vector<std::string> tables;
  for (const Service service : kServices) {
    const bool canList =
        g_engine != nullptr && choice.services.Contains(service);
    if (canList) {
      tables.push_back(g_engine->VoiceTable(service, profile));
    }
  }
  return ReaderPrelude(
      ProcessToken(), tables,
      {.isPrivateWindow = edge::IsPrivateProfile(browserContext),
       .hasEdgesLanguages = choice.hasEdgesLanguages,
       .keptPick = KeptPickLiteral()});
}

// On the UI thread, as a voice box is shown: the readers of InPrivate windows
// are told they are one, which puts the account note in the names of the voices
// that use one. A pick made from then on is the window's own; a reader that was
// never told leaves the DLL to refuse the text of an account's voice.
inline void TellPrivateReaders() {
  const ReadAloudChoice wanted = Wanted();
  if (wanted.services.IsEmpty()) {
    return;
  }
  edge::RunInReaders([&wanted](const void* context) {
    return edge::IsPrivateProfile(context) ? PreludeFor(wanted, context)
                                           : std::string("void 0;");
  });
}

// On the UI thread: the readers that list a service's voices get the lists and
// the picked voice as they are now.
inline void RefreshReaders(const char* reason) {
  const ReadAloudChoice wanted = Wanted();
  if (!wanted.HasReaderScript()) {
    return;
  }
  const int readerCount = edge::RunInReaders([&wanted](const void* context) {
    return PreludeFor(wanted, context);
  });
  Log("[voices] %s, in %d open reader frame(s)", reason, readerCount);
}

// What a voice box of `browserContext` is to know of the services' accounts.
[[nodiscard]] inline VoiceBoxAccounts AccountsOf(const void* browserContext) {
  const ProfileId profile = ProfileIdOf(browserContext);
  return {.signedOut = ServicesThat([profile](Service service) {
            return g_engine != nullptr &&
                   g_engine->IsSignedOut(service, profile);
          }),
          .signedIn = g_engine ? g_engine->SignedInAccounts(profile)
                               : std::string{kNoAccounts},
          .canConnect = edge::IsRegularProfile(browserContext)};
}

// The voice boxes show who is signed in now. A task for the engine's window, which
// any thread may post. The readers are not told of a sign-in that ended: one whose
// voice leaves its list pauses, and a Microsoft voice is just reading on there.
inline void ShowAccounts() {
  ShowAccountsInBoxes(AccountsOf);
}

// `utterance` was to be read in a voice of `service` as its sign-in ended.
inline void ShowSignInEnded(Service service, const void* utterance) {
  TellSignInExpired(service, utterance);
  ShowAccounts();
}

// A task for the engine's window, which any thread may post.
inline void ShowVoicesRead() {
  RefreshReaders("a service's voices read");
  ShowAccounts();
}

// On the UI thread: the voice boxes get the lists of `choice`, with what is
// known by now of the services' accounts, of Microsoft's voices and of the
// playback devices.
inline void UpdateVoiceBoxes(const ReadAloudChoice& choice) {
  const bool canListOutputs = g_engine != nullptr && choice.hasOutputChoice;
  UpdateProviderBoxes(
      {.offered = choice.services,
       .hasEdgesLanguages = choice.hasEdgesLanguages,
       .edgeVoiceDetails = g_engine ? g_engine->EdgeVoiceDetails()
                                    : std::string{kNoEdgeVoiceDetails},
       .outputs = canListOutputs ? g_engine->AudioOutputs()
                                 : std::string{kNoAudioOutputs}},
      LikelyBoxGrowthFor(choice), AccountsOf);
}

// The voice boxes show what Microsoft says of its voices. A task for the engine's
// window, which any thread may post.
inline void ShowEdgeVoiceDetails() {
  if (g_engine) {
    ShowInBoxes(kShowEdgeVoiceDetailsFunction, g_engine->EdgeVoiceDetails());
  }
}

// On the UI thread: Edge's own voices are heard from the device ours are. That
// is Windows' default without an engine, and while the user has no choice of
// it.
inline void RouteEdgeVoicesAsOurs() {
  const bool isDeviceOurs = g_engine != nullptr && !g_isGoingAway;
  RouteEdgeVoices(isDeviceOurs ? g_engine->AudioOutput()
                               : std::string{edge::kDefaultOutputId});
}

// The same, and the voice boxes that list the devices show it: another one was
// chosen, or came or went. A task for the engine's window, which any thread may
// post.
inline void UpdateAudioOutput() {
  RouteEdgeVoicesAsOurs();
  const bool canShow = g_engine != nullptr && Wanted().hasOutputChoice;
  if (canShow) {
    ShowInBoxes(kShowOutputsFunction, g_engine->AudioOutputs());
  }
}

inline VoiceEngine* EngineOrNew(void* controller) {
  if (!g_engine) {
    g_engine = VoiceEngine::Create(controller,
                                   {.voicesChanged = &ShowVoicesRead,
                                    .accountsChanged = &ShowAccounts,
                                    .signInEnded = &ShowSignInEnded,
                                    .edgeVoicesChanged = &ShowEdgeVoiceDetails,
                                    .outputsChanged = &UpdateAudioOutput})
                   .release();
    if (g_engine) {
      g_engine->UseChosenAudioOutput(Wanted().hasOutputChoice);
    }
  }
  const bool hasEngineAndController =
      g_engine != nullptr && (controller != nullptr);
  if (hasEngineAndController) {
    g_engine->UseController(controller);
  }
  return g_engine;
}

}  // namespace edgeplus::voices
