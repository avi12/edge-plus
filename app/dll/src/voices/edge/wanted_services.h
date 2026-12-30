// wanted_services.h — has everything follow the panel's switches for Read
// Aloud. UI thread only, but for DestroyClosedEngines.
#pragma once
#include <windows.h>
#include <memory>
#include <mutex>
#include <string>
#include <utility>
#include <vector>
#include "core/log.h"
#include "core/shared/config.h"
#include "edge/api/speech/readers.h"
#include "voices/edge/offered_services.h"
#include "voices/edge/voice_lists.h"
#include "voices/edge/engine/service_set.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/engine/voice_engine.h"
#include "voices/edge/engine/voices_folder.h"
#include "voices/edge/reader/reader_script.h"
#include "voices/edge/sign_in/sign_in_notice.h"

namespace edgeplus::voices {

// The engines that are closed but not destroyed yet, handed from the UI thread
// to the DLL's own. An engine's threads may be waiting for a sound device that
// is slow to open, and the UI thread must not wait for them.
inline constinit std::mutex g_closedLock;
inline constinit std::vector<VoiceEngine*> g_closedEngines;
// Set when one was added; auto-reset, made and closed with the DLL's other
// events (dllmain.cpp).
inline constinit HANDLE g_engineClosedEvent = nullptr;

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

// The services of `choice` have their switch on. The readers already open follow, and how many
// frames that were is returned; one opened later is given its script as Edge
// asks for it. A service that isn't wanted any more is cut off first: what it
// was saying ends, and nothing more is asked of its site. The last list of its
// voices is deleted too, once nothing can write it.
inline int ApplyToReaders(const ReadAloudChoice& choice) {
  CloseSignInNotices();
  const std::wstring folder = VoicesFolderPath();
  for (const Service service : kServices) {
    if (choice.services.Contains(service)) {
      continue;
    }
    if (g_engine) {
      g_engine->Retire(service);
    }
    split_remove_voices(folder.data(), folder.size(), service);
  }
  return edge::RunInReaders([&choice](const void* context) {
    return choice.HasReaderScript() ? PreludeFor(choice, context)
                                    : ReaderRemoveScript();
  });
}

inline void LogChoice(const ReadAloudChoice& choice, int readerCount) {
  const auto stateOf = [](bool isOn) {
    return isOn ? "on" : "off";
  };
  Log("[voices] Google %s, Anthropic %s, OpenAI %s, audio output %s, Microsoft "
      "by language %s, told to %d open reader frame(s)",
      stateOf(choice.services.hasGoogle), stateOf(choice.services.hasClaude),
      stateOf(choice.services.hasChatgpt), stateOf(choice.hasOutputChoice),
      stateOf(choice.hasEdgesLanguages), readerCount);
}

// The engine lives as long as anything of `choice` is wanted. The readers hear
// only of what is another thing to them.
inline void ApplyChoice(const ReadAloudChoice& choice) {
  if (g_given == choice) {
    return;
  }
  const bool isSameInReaders = g_given && g_given->IsSameInReaders(choice);
  g_given = choice;
  if (!choice.IsEmpty()) {
    EngineOrNew(nullptr);
  }
  const int readerCount = isSameInReaders ? 0 : ApplyToReaders(choice);
  LogChoice(choice, readerCount);
  if (g_engine) {
    g_engine->UseChosenAudioOutput(choice.hasOutputChoice);
  }
  UpdateVoiceBoxes(choice);
  // Only for a Read Aloud that is open: nobody is asked otherwise. A voice box
  // has it done as it is shown (box_detours.h).
  if (readerCount > 0) {
    ReadVoicesOf(choice);
  }
  const bool shouldRetireEngine = g_engine != nullptr && choice.IsEmpty();
  if (shouldRetireEngine) {
    RetireEngine();
  }
  RouteEdgeVoicesAsOurs();
}

inline void ApplyConfig(const config::Wire& wire) {
  ApplyChoice(SwitchedOn(wire));
}

// As a reader or a voice box opens: an Edge that had no window was not told of
// a switch.
inline void CatchUpWithSwitches() {
  if (!g_isGoingAway) {
    ApplyChoice(SwitchedOnNow());
  }
}

}  // namespace edgeplus::voices
