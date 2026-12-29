// utterance.h — one text Edge was asked to speak (content::TtsUtteranceImpl):
// what it says, in which voice and how, and dropping it.
#pragma once
#include <cstdint>
#include <string>
#include <string_view>
#include "edge/api/binding.h"
#include "edge/api/strings.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

[[nodiscard]] inline int UtteranceId(const void* utterance) {
  return Field<int32_t>(utterance, edge155::off::TTSUTTERANCE_id);
}

// The profile whose page it is from; null once that goes away.
[[nodiscard]] inline const void* UtteranceBrowserContext(
    const void* utterance) {
  return Field<const void*>(utterance,
                            edge155::off::TTSUTTERANCE_browser_context);
}

[[nodiscard]] inline std::string UtteranceUtf8Text(const void* utterance) {
  return std::string(LibcxxStringCharacters<char>(
      SubobjectAt(utterance, edge155::off::TTSUTTERANCE_text)));
}

// In UTF-16, which every place Edge is told about counts in.
[[nodiscard]] inline std::wstring UtteranceText(const void* utterance) {
  return Utf8ToWide(UtteranceUtf8Text(utterance));
}

// These views last as long as the utterance.
[[nodiscard]] inline std::string_view UtteranceLanguage(const void* utterance) {
  return LibcxxStringCharacters<char>(
      SubobjectAt(utterance, edge155::off::TTSUTTERANCE_language));
}
[[nodiscard]] inline std::string_view UtteranceEngineId(const void* utterance) {
  return LibcxxStringCharacters<char>(
      SubobjectAt(utterance, edge155::off::TTSUTTERANCE_engine_id));
}

// Less than zero when nobody set it.
[[nodiscard]] inline double UtteranceRate(const void* utterance) {
  return Field<double>(utterance, edge155::off::TTSUTTERANCE_rate);
}
[[nodiscard]] inline double UtteranceVolume(const void* utterance) {
  return Field<double>(utterance, edge155::off::TTSUTTERANCE_volume);
}

// Which engine speaks it, so that Edge's Stop, Pause and Resume name it. Edge
// leaves the field empty until the utterance is spoken. At most
// kStdStringInlineCapacity characters.
inline void SetUtteranceEngineId(void* utterance, std::string_view engineId) {
  FillEmptyStdString(
      SubobjectAt(utterance, edge155::off::TTSUTTERANCE_engine_id), engineId);
}

// Destroys an utterance nobody will hear of any more, as Edge does once a
// preload was handed over. `owner` is the std::unique_ptr holding it, left
// empty.
inline void DropUtterance(void** owner) {
  void* utterance = *owner;
  *owner = nullptr;
  if (!utterance) {
    return;
  }
  Field<bool>(utterance, edge155::off::TTSUTTERANCE_finished) = true;
  constexpr uint32_t kFreeMemory = 1;
  using DestructorFn = void*(__fastcall*)(void*, uint32_t);
  VirtualFunction<DestructorFn>(
      utterance, edge155::off::TTSUTTERANCE_vtbl_destructor)(utterance,
                                                             kFreeMemory);
}

}  // namespace edgeplus::edge
