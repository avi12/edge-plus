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
#include "voices/edge/engine/speaker.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/engine/voices_folder.h"
#include "voices/edge/pages/edge_pages.h"
#include "voices/edge/providers/provider_script.h"
#include "voices/edge/reader/speech_token.h"

namespace edgeplus::voices {

// Whether the device the voices are heard from can be chosen.
[[nodiscard]] inline bool CanChooseOutput() {
  return availability::IsAvailable(edge155::signatures::Feature::kAudioOutput);
}

// How much higher than Edge makes it a box is likely to be with the lists for
// `offered` in it, before its script has told.
[[nodiscard]] inline int LikelyBoxGrowthFor(const ServiceSet& offered) {
  if (offered.IsEmpty()) {
    return 0;
  }
  const std::wstring folder = VoicesFolderPath();
  const std::vector<Service> services = ServicesOf(offered);
  return split_likely_voice_box_growth(folder.data(), folder.size(),
                                       services.data(), services.size(),
                                       CanChooseOutput());
}

// Tells the boxes apart. Its page is Edge's own and tells no site.
[[nodiscard]] inline std::string VoiceBoxName(const void* voiceBox) {
  return std::to_string(AddressOf(voiceBox));
}

// The script in a box `told` what is there now: the box gets the height for that.
inline void FitVoiceBox(std::string_view told, const ServiceSet& offered) {
  using edge155::signatures::Feature;
  std::string boxName;
  const int growth = split_told_voice_box_growth(told.data(), told.size(),
                                                 &KeepText, &boxName);
  const std::vector<void*> voiceBoxes = edge::LiveVoiceBoxes();
  const auto voiceBox = std::ranges::find(voiceBoxes, boxName, VoiceBoxName);
  const bool canFit = voiceBox != voiceBoxes.end() && !offered.IsEmpty() &&
                      availability::IsAvailable(Feature::kVoiceProviders);
  if (canFit) {
    edge::ResizeVoiceBox(*voiceBox, growth);
  }
}

// What `voiceBox` is to know of the accounts, `isSignedOut` telling of a service and
// a profile whether nobody is signed in there.
template <class IsSignedOut>
[[nodiscard]] inline VoiceBoxAccounts AccountsOf(void* voiceBox,
                                                 IsSignedOut isSignedOut) {
  const void* browserContext = edge::BrowserContextOf(voiceBox);
  const ProfileId profile = service_pages::ProfileIdOf(browserContext);
  return {.signedOut = ServicesThat([&](Service service) {
            return isSignedOut(service, profile);
          }),
          .canConnect = edge::IsRegularProfile(browserContext)};
}

// Gives each box the lists with `contents`, or takes them out when no service is
// offered.
template <class IsSignedOut>
inline void UpdateProviderBoxes(const VoiceBoxContents& contents,
                                IsSignedOut isSignedOut) {
  using edge155::signatures::Feature;
  if (!availability::IsAvailable(Feature::kVoiceProviders)) {
    return;
  }
  const int growth = LikelyBoxGrowthFor(contents.offered);
  for (void* voiceBox : edge::LiveVoiceBoxes()) {
    edge::ResizeVoiceBox(voiceBox, growth);
    const bool hasRun = edge::RunMainWorldScriptUnanswered(
        voiceBox,
        ProviderPickerScript(contents, ProcessToken(),
                             {.name = VoiceBoxName(voiceBox),
                              .accounts = AccountsOf(voiceBox, isSignedOut)}));
    Log("[voices] the lists of a voice box: %s",
        hasRun ? "updated" : "not reached");
  }
}

// The boxes that have the lists show who is signed in now.
template <class IsSignedOut>
inline void ShowAccountsInBoxes(IsSignedOut isSignedOut) {
  for (void* voiceBox : edge::LiveVoiceBoxes()) {
    edge::RunMainWorldScriptUnanswered(
        voiceBox,
        ShowScript(kShowAccountsFunction,
                   AccountsLiteral(AccountsOf(voiceBox, isSignedOut))));
  }
}

// The same for `outputs`, a literal of the playback devices.
inline void ShowOutputsInBoxes(std::string_view outputs) {
  for (void* voiceBox : edge::LiveVoiceBoxes()) {
    edge::RunMainWorldScriptUnanswered(
        voiceBox, ShowScript(kShowOutputsFunction, outputs));
  }
}

}  // namespace edgeplus::voices
