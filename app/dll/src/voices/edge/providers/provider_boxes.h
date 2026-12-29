// provider_boxes.h — the lists we add to the voice boxes that Edge has: "Provider",
// whose voices to choose from, above the voices, and "Audio output", where to hear
// them, below; and how high a box is with them. UI thread only.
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

// Whether the device the voices are heard from can be chosen.
[[nodiscard]] inline bool CanChooseOutput() {
  return availability::IsAvailable(edge155::signatures::Feature::kAudioOutput);
}

// How much higher than Edge makes it a box is with the lists for `offered` in it,
// which may have taken Edge's link to more voices out.
[[nodiscard]] inline int BoxGrowthFor(const ServiceSet& offered,
                                      bool isLinkShown) {
  if (offered.IsEmpty()) {
    return 0;
  }
  const int listCount = CanChooseOutput() ? 2 : 1;
  const int listsGrowth = listCount * kVoiceBoxListGrowth;
  return isLinkShown ? listsGrowth : listsGrowth - kMoreVoicesLinkHeight;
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

// Gives each box the lists with `contents`, or takes them out when no service is
// offered.
inline void UpdateProviderBoxes(const VoiceBoxContents& contents) {
  using edge155::signatures::Feature;
  if (!availability::IsAvailable(Feature::kVoiceProviders)) {
    return;
  }
  const int growth = LikelyBoxGrowthFor(contents.offered);
  for (void* voiceBox : edge::LiveVoiceBoxes()) {
    edge::ResizeVoiceBox(voiceBox, growth);
    const bool hasRun = edge::RunMainWorldScriptUnanswered(
        voiceBox,
        ProviderPickerScript(contents, ProcessToken(), VoiceBoxName(voiceBox)));
    Log("[voices] the lists of a voice box: %s",
        hasRun ? "updated" : "not reached");
  }
}

// The boxes that have the lists show `outputs`, a literal of the playback devices.
inline void ShowOutputsInBoxes(std::string_view outputs) {
  for (void* voiceBox : edge::LiveVoiceBoxes()) {
    edge::RunMainWorldScriptUnanswered(voiceBox, ShowOutputsScript(outputs));
  }
}

}  // namespace edgeplus::voices
