// speech_report_test.cpp — unit tests for what Edge is told of the speech.
#include "voices/edge/engine/speech_report.h"

#include <string>

#include "check.h"

namespace {

using edgeplus::edge::kNoCharIndex;
using edgeplus::edge::kNoLength;
using edgeplus::edge::TtsEvent;
using edgeplus::edge::TtsEventType;
using edgeplus::test::Check;
using edgeplus::test::RunAll;
using edgeplus::voices::SpeechEvent;
using edgeplus::voices::SpeechReport;
using edgeplus::voices::TtsEventFor;

constexpr int kUtteranceId = 7;
constexpr size_t kWordStart = 12;
constexpr size_t kWordLength = 5;

void CheckEvent(const SpeechReport& report, const TtsEvent& wanted,
                const char* what) {
  const TtsEvent got = TtsEventFor(report);
  const bool isSame = got.type == wanted.type &&
                      got.charIndex == wanted.charIndex &&
                      got.length == wanted.length;
  Check(isSame, what,
        std::to_string(static_cast<int>(got.type)) + " at " +
            std::to_string(got.charIndex) + ", " + std::to_string(got.length));
}

void TestWordKeepsItsPlace() {
  CheckEvent({kUtteranceId, SpeechEvent::kWord, kWordStart, kWordLength},
             {TtsEventType::kWord, static_cast<int>(kWordStart),
              static_cast<int>(kWordLength)},
             "a word is told with its place");
}

void TestStartAndEndHaveNoLength() {
  CheckEvent({kUtteranceId, SpeechEvent::kStart, 0, 0},
             {TtsEventType::kStart, 0, kNoLength}, "a start is at 0");
  CheckEvent({kUtteranceId, SpeechEvent::kEnd, kWordStart, 0},
             {TtsEventType::kEnd, static_cast<int>(kWordStart), kNoLength},
             "an end is at the text's length");
}

void TestFailureIsToldAsOne() {
  CheckEvent({kUtteranceId, SpeechEvent::kError, 0, 0},
             {TtsEventType::kError, kNoCharIndex, kNoLength},
             "a failure is told as one, so that a Microsoft voice reads on");
}

void TestNoSoundPausesTheReader() {
  CheckEvent({kUtteranceId, SpeechEvent::kNoSound, 0, 0},
             {TtsEventType::kInterrupted, kNoCharIndex, kNoLength},
             "no other voice is asked when this computer can't play");
}

}  // namespace

int main() {
  return RunAll({TestWordKeepsItsPlace, TestStartAndEndHaveNoLength,
                 TestFailureIsToldAsOne, TestNoSoundPausesTheReader});
}
