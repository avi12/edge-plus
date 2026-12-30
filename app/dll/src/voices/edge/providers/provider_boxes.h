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
#include "edge/api/page/web_contents.h"
#include "edge/api/speech/voice_box.h"
#include "edge/api/window/profile_kind.h"
#include "edge/resolve/availability.h"
#include "voices/edge/offered_services.h"
#include "voices/edge/engine/service_set.h"
#include "voices/edge/engine/speaker.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/engine/voices_folder.h"
#include "voices/edge/providers/provider_script.h"
#include "voices/edge/reader/speech_token.h"

namespace edgeplus::voices {

// Whether the device the voices are heard from can be chosen.
[[nodiscard]] inline bool CanChooseOutput() {
  return availability::IsAvailable(edge155::signatures::Feature::kAudioOutput);
}

// How much higher than Edge makes it a box is likely to be with the lists for
// `listed` in it, before its script has told.
[[nodiscard]] inline int LikelyBoxGrowthFor(const ServiceSet& listed) {
  if (listed.IsEmpty()) {
    return 0;
  }
  const std::wstring folder = VoicesFolderPath();
  const std::vector<Service> offered = ServicesOf(ConnectedOf(listed));
  return split_likely_voice_box_growth(folder.data(), folder.size(),
                                       offered.data(), offered.size(),
                                       CanChooseOutput());
}

// Tells the boxes apart. Its page is Edge's own and tells no site.
[[nodiscard]] inline std::string VoiceBoxName(const void* voiceBox) {
  return std::to_string(AddressOf(voiceBox));
}

// The script in a box `told` what is there now: the box gets the height for that.
inline void FitVoiceBox(std::string_view told, const ServiceSet& listed) {
  using edge155::signatures::Feature;
  std::string boxName;
  const int growth = split_told_voice_box_growth(told.data(), told.size(),
                                                 &KeepText, &boxName);
  const std::vector<void*> voiceBoxes = edge::LiveVoiceBoxes();
  const auto voiceBox = std::ranges::find(voiceBoxes, boxName, VoiceBoxName);
  const bool canFit = voiceBox != voiceBoxes.end() && !listed.IsEmpty() &&
                      availability::IsAvailable(Feature::kVoiceProviders);
  if (canFit) {
    edge::ResizeVoiceBox(*voiceBox, growth);
  }
}

// Gives each box the lists with `contents`, or takes them out when no service is
// listed.
inline void UpdateProviderBoxes(const VoiceBoxContents& contents) {
  using edge155::signatures::Feature;
  if (!availability::IsAvailable(Feature::kVoiceProviders)) {
    return;
  }
  const int growth = LikelyBoxGrowthFor(contents.listed);
  for (void* voiceBox : edge::LiveVoiceBoxes()) {
    edge::ResizeVoiceBox(voiceBox, growth);
    const bool hasRun = edge::RunMainWorldScriptUnanswered(
        voiceBox,
        ProviderPickerScript(contents, ProcessToken(),
                             {.name = VoiceBoxName(voiceBox),
                              .hasAccounts = edge::IsRegularProfile(
                                  edge::BrowserContextOf(voiceBox))}));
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
