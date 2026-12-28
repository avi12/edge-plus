// box_detours.h — the detours that give a voice box its "Provider" list: as its page
// is made, and the room for it each time Edge shows the box.
#pragma once
#include <array>
#include "core/cloak.h"
#include "edge/api/binding.h"
#include "edge/api/page/scripts.h"
#include "edge/geom.h"
#include "edge/offsets.h"
#include "edge/resolve/availability.h"
#include "voices/edge/online_voices.h"
#include "voices/edge/providers/provider_boxes.h"

namespace edgeplus::voices {

using CreatePageHandler_t = void(__fastcall*)(void*, void*, void*);
inline constinit CreatePageHandler_t o_create_page_handler = nullptr;

// A page asks for its handler with all its elements in place. The bar's asks
// too; the boxes then get what they have.
inline void __fastcall h_create_page_handler(void* readAloudUi, void* page,
                                             void* receiver) {
  const edge::RunningDetour running;
  o_create_page_handler(readAloudUi, page, receiver);
  const ServiceSet offered = Offered();
  if (!offered.IsEmpty()) {
    UpdateProviderBoxes(offered);
  }
}

using ShowVoiceBox_t = void(__fastcall*)(void*, const Rect*, void**, void*,
                                         void*);
inline constinit ShowVoiceBox_t o_show_voice_box = nullptr;

inline void __fastcall h_show_voice_box(void* bubble, const Rect* bounds,
                                        void** shownBubble, void* onShown,
                                        void* onClosed) {
  const edge::RunningDetour running;
  TellPrivateReaders();
  // A copy that Edge can write to: it adds the border.
  Rect grown = *bounds;
  if (availability::IsAvailable(
          edge155::signatures::Feature::kVoiceProviders)) {
    const int growth = BoxGrowthFor(Offered());
    grown.height += growth;
    edge::SetVoiceBubbleGrowth(bubble, growth);
  }
  // Edge moves the box into place only after it has shown it.
  const ScopedShowCloak cloak;
  o_show_voice_box(bubble, &grown, shownBubble, onShown, onClosed);
}

inline std::array<edge::HookSite, 2> BoxHookSites() {
  return {edge::HookAt(edge155::rva::ReadAloudUI_CreateReadAloudPageHandler,
                       h_create_page_handler, &o_create_page_handler),
          edge::HookAt(edge155::rva::ReadAloudSettingsBubbleView_CreateAndShow,
                       h_show_voice_box, &o_show_voice_box)};
}

// Without it the voices of all are in one list.
inline void InstallProviderBoxes() {
  using edge155::signatures::Feature;
  if (!availability::IsAvailable(Feature::kVoiceProviders)) {
    return;
  }
  const bool isInstalled =
      edge::InstallHooks(BoxHookSites(), "voice providers");
  if (!isInstalled) {
    availability::StandDown(Feature::kVoiceProviders);
  }
}

inline void EnableProviderBoxes() {
  if (availability::IsAvailable(
          edge155::signatures::Feature::kVoiceProviders)) {
    edge::EnableHooks(BoxHookSites());
  }
}

}  // namespace edgeplus::voices
