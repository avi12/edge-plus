// utterance_page.h — the page that a text Edge was asked to speak comes from.
// UI thread only.
#pragma once
#include "edge/api/binding.h"
#include "edge/offsets/addresses/rva_toast.h"

namespace edgeplus::edge {

// Null for a text that no page asked for, and once the page is gone.
[[nodiscard]] inline void* UtteranceWebContents(const void* utterance) {
  using GetFn = void*(__fastcall*)(const void*);
  return Callable<GetFn>(edge155::rva::TtsUtteranceImpl_GetWebContents)(
      utterance);
}

}  // namespace edgeplus::edge
