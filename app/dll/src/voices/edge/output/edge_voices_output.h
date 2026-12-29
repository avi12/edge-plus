// edge_voices_output.h — has the voices Edge brings itself heard from the device
// that is chosen for ours. Microsoft's online voices play in a hidden page of an
// extension that is part of Edge, Windows' own through one speech object.
#pragma once
#include <mutex>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include "core/log.h"
#include "edge/api/page/page_sound.h"
#include "edge/api/page/web_contents.h"
#include "voices/edge/engine/speech_engine.g.h"

namespace edgeplus::voices {

// The extension's page comes and goes with what it has to say.
inline constexpr std::string_view kMicrosoftVoicesSite =
    "chrome-extension://jdiccldimpdaibmpdkjnbmckianbfold/";

[[nodiscard]] inline bool IsMicrosoftVoicesPage(std::string_view url) {
  return url.starts_with(kMicrosoftVoicesSite);
}

// The device in use for them, set on the UI thread and read on any.
class OutputInUse {
 public:
  [[nodiscard]] std::string Id() const {
    const std::scoped_lock lock(lock_);
    return id_.value_or(std::string(edge::kDefaultOutputId));
  }

  // Whether it is another one than before.
  [[nodiscard]] bool Change(std::string_view id) {
    const std::scoped_lock lock(lock_);
    const bool isAnother =
        (id_ ? std::string_view(*id_) : edge::kDefaultOutputId) != id;
    if (isAnother) {
      id_ = id;
    }
    return isAnother;
  }

 private:
  mutable std::mutex lock_;
  // Nothing until one was chosen: Windows' default.
  std::optional<std::string> id_;
};
inline constinit OutputInUse g_edgeVoicesOutput;

// On the UI thread: all of them from `outputId` on, also what is being said by
// one of Microsoft's.
inline void RouteEdgeVoices(std::string_view outputId) {
  if (!g_edgeVoicesOutput.Change(outputId)) {
    return;
  }
  for (void* page : edge::LivePagesWhere(IsMicrosoftVoicesPage)) {
    edge::SetPageOutput(edge::LiveMainFrame(page), std::string(outputId));
  }
}

// On the UI thread, before a frame plays its first sound.
inline void RouteFrame(void* frame) {
  if (IsMicrosoftVoicesPage(edge::FrameUrl(frame))) {
    edge::SetPageOutput(frame, g_edgeVoicesOutput.Id());
  }
}

// What the speech object was last told, by this copy of the DLL. Only on the
// thread that speaks.
inline constinit std::optional<std::string> g_windowsVoicesOutput;

// On the thread that speaks, before `voice`, the ISpVoice, says the next text.
// It stays with the device when this DLL goes.
inline void RouteWindowsVoices(void* voice) {
  std::string wanted = g_edgeVoicesOutput.Id();
  if (g_windowsVoicesOutput == wanted) {
    return;
  }
  const bool isSet =
      split_set_windows_voice_output(voice, wanted.data(), wanted.size());
  if (!isSet) {
    Log("[voices] Windows' voices stay on their audio output");
    g_windowsVoicesOutput.reset();
    return;
  }
  g_windowsVoicesOutput = std::move(wanted);
}

}  // namespace edgeplus::voices
