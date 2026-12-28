// tts_event.h — pure: what Edge is told about an utterance being spoken, in the
// numbers content::TtsEventType has.
#pragma once
#include <cstdint>

namespace edgeplus::edge {

// A type Edge does not know is a CHECK, so nothing outside this list is sent.
enum class TtsEventType : int32_t {
  kStart = 0,
  kEnd = 1,
  kWord = 2,
  // Final. Read Aloud pauses and shows Play.
  kInterrupted = 5,
  // Final. Edge's script would answer it by going on with the next block, and
  // so send a whole page after one failure: only for an utterance of our own
  // script (voices/edge/reader/reader_speech.h), which has a Microsoft voice read on.
  kError = 7,
};

// Edge's own callers pass these when an event has no place in the text.
inline constexpr int kNoCharIndex = -1;
inline constexpr int kNoLength = -1;

struct TtsEvent {
  TtsEventType type = TtsEventType::kStart;
  // In UTF-16 units of the utterance's text.
  int charIndex = kNoCharIndex;
  int length = kNoLength;
};

}  // namespace edgeplus::edge
