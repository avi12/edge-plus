// tts_controller.h — Edge's speech controller (content::TtsControllerImpl, one
// for the whole browser process): the utterance it is speaking, and telling it
// how that goes. UI thread only.
#pragma once
#include <cstdint>
#include "edge/api/binding.h"
#include "edge/api/speech/tts_event.h"
#include "edge/api/strings.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

// Null while nothing is being spoken.
[[nodiscard]] inline void* CurrentUtterance(void* controller) {
  return Field<void*>(controller,
                      edge155::off::TTSCONTROLLER_current_utterance);
}

// Makes the utterance the one being spoken and has Edge watch its tab, which
// ends in the engine's Stop when the tab goes. `owner` is the std::unique_ptr
// holding it, left empty.
inline void SetCurrentUtterance(void* controller, void** owner) {
  using Fn = void(__fastcall*)(void*, void**);
  Callable<Fn>(edge155::rva::TtsControllerImpl_SetCurrentUtterance)(controller,
                                                                    owner);
}

// Tells Edge about the utterance `utteranceId`; one that is not being spoken any
// more is ignored. A final event destroys the utterance and may start the next
// one before this returns, so no lock may be held.
inline void SendTtsEvent(void* controller, int utteranceId,
                         const TtsEvent& event) {
  const StdStringView noMessage;
  using Fn = void(__fastcall*)(void*, int32_t, int32_t, int32_t, int32_t,
                               const StdStringView*);
  Callable<Fn>(edge155::rva::TtsControllerImpl_OnTtsEvent)(
      controller, utteranceId, static_cast<int32_t>(event.type),
      event.charIndex, event.length, &noMessage);
}

}  // namespace edgeplus::edge
