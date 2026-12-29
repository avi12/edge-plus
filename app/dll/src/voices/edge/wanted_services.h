// wanted_services.h — has everything follow which services are wanted: the panel's
// switches, and the accounts that were disconnected in a voice box. UI thread only,
// but for DestroyClosedEngines.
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

// "on", "off", or that only its account is disconnected.
[[nodiscard]] inline const char* StateOf(Service service,
                                         const ServiceSet& listed,
                                         const ServiceSet& wanted) {
  if (wanted.Contains(service)) {
    return "on";
  }
  return listed.Contains(service) ? "disconnected" : "off";
}

// `listed` have their switch on. The readers already open follow; one opened
// later is given its script as Edge asks for it. A service that isn't wanted any
// more is cut off first: what it was saying ends, and nothing more is asked of its
// site. The last list of its voices is deleted too, once nothing can write it.
inline void ApplyServices(const ServiceSet& listed) {
  const ServiceSet wanted = ConnectedOf(listed);
  const bool isUnchanged = g_boxesHave == listed && g_readersHave == wanted;
  if (isUnchanged) {
    return;
  }
  g_boxesHave = listed;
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
  if (!listed.IsEmpty()) {
    EngineOrNew(nullptr);
  }
  const int readerCount = edge::RunInReaders([&wanted](const void* context) {
    return wanted.IsEmpty() ? ReaderRemoveScript()
                            : PreludeFor(wanted, context);
  });
  Log("[voices] Google %s, Anthropic %s, OpenAI %s, in %d open reader frame(s)",
      StateOf(Service::kGoogle, listed, wanted),
      StateOf(Service::kClaude, listed, wanted),
      StateOf(Service::kChatgpt, listed, wanted), readerCount);
  UpdateVoiceBoxes(listed);
  // Only for a Read Aloud that is open: the account is not asked otherwise.
  if (readerCount > 0) {
    ReadVoicesOf(listed);
  }
  const bool shouldRetireEngine = g_engine != nullptr && listed.IsEmpty();
  if (shouldRetireEngine) {
    RetireEngine();
  }
  RouteEdgeVoicesAsOurs();
}

// The panel's switches. One that the user turns off lets the account be used again
// once it is on: that is asking for its voices anew. A service that is gone
// because it stood down in this Edge stays as the user left it.
inline void ApplyConfig(const config::Wire& wire) {
  const ServiceSet listed = SwitchedOn(wire);
  const ServiceSet listable = Listable();
  const ServiceSet gone = Without(g_boxesHave.value_or(ServiceSet{}), listed);
  for (const Service service : kServices) {
    const bool isTurnedOff =
        gone.Contains(service) && listable.Contains(service);
    if (isTurnedOff) {
      SetAccountConnected(service, true);
    }
  }
  ApplyServices(listed);
}

}  // namespace edgeplus::voices
