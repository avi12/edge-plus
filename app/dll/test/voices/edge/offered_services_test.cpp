// Unit tests for offered_services.h: what the switches in the config file ask
// for.
#include "check.h"
#include "voices/edge/offered_services.h"

namespace edgeplus::voices {

using edge155::signatures::Feature;
using test::Check;

namespace {

void CheckEachSwitchAlone() {
  Check(SwitchedOn({}).IsEmpty(), "with every switch off nothing is wanted");
  Check(SwitchedOn({.chatgptVoicesActive = 1}) ==
            ReadAloudChoice{.services = {.hasChatgpt = true}},
        "a service brings no list of outputs and no languages");
  Check(SwitchedOn({.audioOutputActive = 1}) ==
            ReadAloudChoice{.hasOutputChoice = true},
        "the output can be chosen without a service");
  Check(SwitchedOn({.voicesByLanguageActive = 1}) ==
            ReadAloudChoice{.hasEdgesLanguages = true},
        "Microsoft's voices go by language without a service");
}

void CheckReaderScript() {
  Check(!SwitchedOn({.audioOutputActive = 1}).HasReaderScript(),
        "the readers need no script for the audio output");
  const ReadAloudChoice languages = SwitchedOn({.voicesByLanguageActive = 1});
  Check(languages.HasReaderScript(),
        "they do to have a voice follow the page's language");
  Check(!languages.IsSameInReaders({}), "and hear when that is switched");
  Check(ReadAloudChoice{.hasOutputChoice = true}.IsSameInReaders({}),
        "but not of the audio output");
}

// Last: a feature that stood down stays so.
void CheckStoodDownFeatures() {
  constexpr config::Wire kEverySwitchOn{.googleVoicesActive = 1,
                                        .audioOutputActive = 1,
                                        .voicesByLanguageActive = 1};
  availability::StandDown(Feature::kVoiceProviders);
  Check(SwitchedOn(kEverySwitchOn) ==
            ReadAloudChoice{.services = {.hasGoogle = true}},
        "without the voice box the services are left");
  availability::StandDown(Feature::kGoogleVoices);
  Check(SwitchedOn(kEverySwitchOn).IsEmpty(),
        "nothing is left when no script can tell us anything");
}

}  // namespace

}  // namespace edgeplus::voices

int main() {
  return edgeplus::test::RunAll({&edgeplus::voices::CheckEachSwitchAlone,
                                 &edgeplus::voices::CheckReaderScript,
                                 &edgeplus::voices::CheckStoodDownFeatures});
}
