// provider_boxes.h — the "Provider" list in the voice boxes that Edge has: whose
// voices to choose from, above the voices; and how high a box is with it. UI
// thread only.
#pragma once
#include <algorithm>
#include <string>
#include <string_view>
#include <vector>
#include "core/address.h"
#include "core/log.h"
#include "edge/api/page/scripts.h"
#include "edge/api/speech/voice_box.h"
#include "edge/resolve/availability.h"
#include "voices/edge/engine/service_set.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/engine/voices_folder.h"
#include "voices/edge/providers/provider_script.h"
#include "voices/edge/reader/speech_token.h"

namespace edgeplus::voices {

// How much higher than Edge makes it a box is with the list for `offered` in it,
// which may have taken Edge's link to more voices out.
[[nodiscard]] inline int BoxGrowthFor(const ServiceSet& offered,
                                      bool isLinkShown) {
  if (offered.IsEmpty()) {
    return 0;
  }
  return isLinkShown ? kVoiceProvidersGrowth
                     : kVoiceProvidersGrowth - kMoreVoicesLinkHeight;
}

// The same for a box whose script has not told yet: the link is out while a
// voice we added is in use.
[[nodiscard]] inline int LikelyBoxGrowthFor(const ServiceSet& offered) {
  const std::wstring folder = VoicesFolderPath();
  return BoxGrowthFor(offered,
                      !split_is_added_voice_kept(folder.data(), folder.size()));
}

// Tells the boxes apart. Its page is Edge's own and tells no site.
[[nodiscard]] inline std::string VoiceBoxName(const void* voiceBox) {
  return std::to_string(AddressOf(voiceBox));
}

// The box named `boxName` tells whether Edge's link is in it: it gets the height
// for that.
inline void FitVoiceBox(const std::string& boxName, const ServiceSet& offered,
                        bool isLinkShown) {
  using edge155::signatures::Feature;
  const std::vector<void*> voiceBoxes = edge::LiveVoiceBoxes();
  const auto told = std::ranges::find(voiceBoxes, boxName, VoiceBoxName);
  const bool canFit = told != voiceBoxes.end() && !offered.IsEmpty() &&
                      availability::IsAvailable(Feature::kVoiceProviders);
  if (canFit) {
    edge::ResizeVoiceBox(*told, BoxGrowthFor(offered, isLinkShown));
  }
}

// Gives each box the list for `offered`, or takes it out when that is empty.
// `edgeVoiceDetails` is for its script (provider_script.h).
inline void UpdateProviderBoxes(const ServiceSet& offered,
                                std::string_view edgeVoiceDetails) {
  using edge155::signatures::Feature;
  if (!availability::IsAvailable(Feature::kVoiceProviders)) {
    return;
  }
  const int growth = LikelyBoxGrowthFor(offered);
  for (void* voiceBox : edge::LiveVoiceBoxes()) {
    edge::ResizeVoiceBox(voiceBox, growth);
    const bool hasRun = edge::RunMainWorldScriptUnanswered(
        voiceBox,
        ProviderPickerScript(offered, ProcessToken(), VoiceBoxName(voiceBox),
                             edgeVoiceDetails));
    Log("[voices] the provider list of a voice box: %s",
        hasRun ? "updated" : "not reached");
  }
}

}  // namespace edgeplus::voices
