// speech_report.h — pure: what the speaker tells about an utterance, and what
// Edge is told of it.
#pragma once
#include "edge/api/speech/tts_event.h"
#include "voices/edge/engine/speech_engine.g.h"

namespace edgeplus::voices {

// Both count a text in UTF-16 units.
[[nodiscard]] inline edge::TtsEvent TtsEventFor(const SpeechReport& report) {
  const auto charIndex = static_cast<int>(report.charIndex);
  switch (report.event) {
    case SpeechEvent::kStart:
      return {.type = edge::TtsEventType::kStart, .charIndex = charIndex};
    case SpeechEvent::kWord:
      return {.type = edge::TtsEventType::kWord,
              .charIndex = charIndex,
              .length = static_cast<int>(report.length)};
    case SpeechEvent::kEnd:
      return {.type = edge::TtsEventType::kEnd, .charIndex = charIndex};
    case SpeechEvent::kError:
      return {.type = edge::TtsEventType::kError};
    case SpeechEvent::kNoSound:
      break;
  }
  return {.type = edge::TtsEventType::kInterrupted};
}

}  // namespace edgeplus::voices
