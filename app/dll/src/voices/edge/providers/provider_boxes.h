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

// How much higher than Edge makes it a box is with the lists for `listed` in it.
// Where Edge's link to more voices was there may be other things, or nothing.
[[nodiscard]] inline int BoxGrowthFor(const ServiceSet& listed,
                                      bool isLineShown) {
  if (listed.IsEmpty()) {
    return 0;
  }
  const int listCount = CanChooseOutput() ? 2 : 1;
  const int listsGrowth = listCount * kVoiceBoxListGrowth;
  return isLineShown ? listsGrowth : listsGrowth - kVoiceBoxLineHeight;
}

// The same for a box whose script has not told yet: only a voice of ours that
// needs no account leaves that line empty.
[[nodiscard]] inline int LikelyBoxGrowthFor(const ServiceSet& listed) {
  const std::wstring folder = VoicesFolderPath();
  const bool isLineShown =
      !split_is_voice_without_account_kept(folder.data(), folder.size());
  return BoxGrowthFor(listed, isLineShown);
}

// Tells the boxes apart. Its page is Edge's own and tells no site.
[[nodiscard]] inline std::string VoiceBoxName(const void* voiceBox) {
  return std::to_string(AddressOf(voiceBox));
}

// The box named `boxName` tells whether anything is on the line under its voices:
// it gets the height for that.
inline void FitVoiceBox(const std::string& boxName, const ServiceSet& listed,
                        bool isLineShown) {
  using edge155::signatures::Feature;
  const std::vector<void*> voiceBoxes = edge::LiveVoiceBoxes();
  const auto told = std::ranges::find(voiceBoxes, boxName, VoiceBoxName);
  const bool canFit = told != voiceBoxes.end() && !listed.IsEmpty() &&
                      availability::IsAvailable(Feature::kVoiceProviders);
  if (canFit) {
    edge::ResizeVoiceBox(*told, BoxGrowthFor(listed, isLineShown));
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
