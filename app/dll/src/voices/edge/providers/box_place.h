// box_place.h — keeps an open voice box under its button. Edge puts the box there
// once, as it shows it; whenever it fits the box to its contents again, as on a
// change of theme, it asks where the box belongs by its anchor, and that is the
// other end of the bar. UI thread only.
#pragma once
#include <optional>
#include "core/address.h"
#include "edge/api/binding.h"
#include "edge/api/speech/voice_box.h"
#include "edge/geom.h"
#include "edge/offsets.h"

namespace edgeplus::voices::box_place {

using GetBubbleBounds_t = Rect*(__fastcall*)(void*, Rect*);
inline constinit GetBubbleBounds_t o_get_bubble_bounds = nullptr;

// The box shown last, the only one that can be open.
struct Place {
  void* delegate = nullptr;
  Rect fromAnchored;  // the change from where its anchor has it
};
inline constinit Place g_place;

// `bounds` is what Edge has just given the box `voiceBubble`.
inline void Remember(void* voiceBubble, const Rect& bounds) {
  void* delegate = FromAddress<void*>(AddressOf(voiceBubble) +
                                      edge155::off::READALOUDBUBBLE_delegate);
  Rect anchored;
  o_get_bubble_bounds(delegate, &anchored);
  g_place = {delegate, ChangeBetween(anchored, bounds)};
}

// A box that was open before this DLL was loaded is where Edge put it. Its size
// may be about to change, so only its corner is taken.
inline void AdoptOpen(void* delegate, const Rect& anchored) {
  void* voiceBubble = FromAddress<void*>(
      AddressOf(delegate) - edge155::off::READALOUDBUBBLE_delegate);
  const std::optional<Rect> bounds = edge::OpenVoiceBubbleBounds(voiceBubble);
  if (bounds) {
    g_place = {delegate, {bounds->x - anchored.x, bounds->y - anchored.y}};
  }
}

// For every bubble of Edge's. A later one can be where a closed box was.
inline Rect* __fastcall h_get_bubble_bounds(void* delegate, Rect* bounds) {
  o_get_bubble_bounds(delegate, bounds);
  const bool isVoiceBox = edge::HasVtable(
      delegate, edge155::rva::ReadAloudSettingsBubbleView_delegate_vftable);
  if (!isVoiceBox) {
    return bounds;
  }
  if (delegate != g_place.delegate) {
    AdoptOpen(delegate, *bounds);
  }
  if (delegate == g_place.delegate) {
    *bounds = Changed(*bounds, g_place.fromAnchored);
  }
  return bounds;
}

}  // namespace edgeplus::voices::box_place
