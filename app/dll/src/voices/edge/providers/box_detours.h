// box_detours.h — the detours that give a voice box its added lists
// (provider_boxes.h) and the skin (read_aloud_skin_mode.h) as its page is made,
// the room for the lists each time Edge shows it, and its place while it is open
// (box_place.h).
#pragma once
#include <array>
#include "chrome/tabs/tab_shape.h"
#include "core/cloak.h"
#include "edge/api/binding.h"
#include "edge/api/in_flight.h"
#include "edge/geom.h"
#include "edge/offsets.h"
#include "edge/resolve/availability.h"
#include "theme/skin/read_aloud_skin_mode.h"
#include "voices/edge/online_voices.h"
#include "voices/edge/providers/box_place.h"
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
  if (tab_shape::g_isCyberpunkSkinOn) {
    read_aloud_skin_mode::ApplyToPages();
  }
  CatchUpWithSwitches();
  const ReadAloudChoice wanted = Wanted();
  if (!wanted.IsEmpty()) {
    UpdateVoiceBoxes(wanted);
  }
}

using ShowVoiceBox_t = void(__fastcall*)(void*, const Rect*, void**, void*,
                                         void*);
inline constinit ShowVoiceBox_t o_show_voice_box = nullptr;

inline void __fastcall h_show_voice_box(void* bubble, const Rect* bounds,
                                        void** shownBubble, void* onShown,
                                        void* onClosed) {
  const edge::RunningDetour running;
  CatchUpWithSwitches();
  TellPrivateReaders();
  const ReadAloudChoice wanted = Wanted();
  // The user may have signed in since the last time, or as somebody else.
  ReadVoicesOf(wanted);
  ReadAccountsOf(wanted);
  // A copy that Edge can write to: it adds the border.
  Rect grown = *bounds;
  if (availability::IsAvailable(
          edge155::signatures::Feature::kVoiceProviders)) {
    // Kept while it is hidden, a box still has the height its script told.
    const int growthNow = edge::VoiceBubbleGrowth(bubble);
    const bool isFitted = growthNow > 0 && !wanted.IsEmpty();
    const int growth = isFitted ? growthNow : LikelyBoxGrowthFor(wanted);
    grown.height += growth;
    edge::SetVoiceBubbleGrowth(bubble, growth);
  }
  // Edge moves the box into place only after it has shown it.
  const ScopedShowCloak cloak;
  o_show_voice_box(bubble, &grown, shownBubble, onShown, onClosed);
  box_place::Remember(bubble, grown);
}

inline std::array<edge::HookSite, 3> BoxHookSites() {
  return {edge::HookAt(edge155::rva::ReadAloudUI_CreateReadAloudPageHandler,
                       h_create_page_handler, &o_create_page_handler),
          edge::HookAt(edge155::rva::ReadAloudSettingsBubbleView_CreateAndShow,
                       h_show_voice_box, &o_show_voice_box),
          edge::HookAt(edge155::rva::BubbleDialogDelegate_GetBubbleBounds,
                       box_place::h_get_bubble_bounds,
                       &box_place::o_get_bubble_bounds)};
}

}  // namespace edgeplus::voices
