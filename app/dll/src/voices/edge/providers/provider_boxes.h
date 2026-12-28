// provider_boxes.h — the "Provider" list in the voice boxes that Edge has: whose
// voices to choose from, above the voices. UI thread only.
#pragma once
#include <string>
#include "core/log.h"
#include "edge/api/page/scripts.h"
#include "edge/api/speech/voice_box.h"
#include "edge/resolve/availability.h"
#include "voices/edge/engine/service_set.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/providers/provider_script.h"

namespace edgeplus::voices {

// How much higher a box is with the list for `offered` in it.
[[nodiscard]] inline int BoxGrowthFor(const ServiceSet& offered) {
  return offered.IsEmpty() ? 0 : kVoiceProvidersGrowth;
}

// Gives each box the list for `offered`, or takes it out when that is empty.
inline void UpdateProviderBoxes(const ServiceSet& offered) {
  using edge155::signatures::Feature;
  if (!availability::IsAvailable(Feature::kVoiceProviders)) {
    return;
  }
  const std::string script = ProviderPickerScript(offered);
  for (void* voiceBox : edge::LiveVoiceBoxes()) {
    edge::ResizeVoiceBox(voiceBox, BoxGrowthFor(offered));
    const bool hasRun = edge::RunMainWorldScriptUnanswered(voiceBox, script);
    Log("[voices] the provider list of a voice box: %s",
        hasRun ? "updated" : "not reached");
  }
}

}  // namespace edgeplus::voices
