// chosen_voice.h — pure: the voice an utterance is to be read with, as its mark
// names it.
#pragma once
#include <string>
#include "voices/edge/engine/speech_engine.g.h"

namespace edgeplus::voices {

struct ChosenVoice {
  Service service;
  // The id the service knows the voice by, as the mark has it: Rust decides
  // whether it can be one.
  std::string voice;
  // The reader marked it as picked in an InPrivate window (reader_script.h):
  // only then may such a window's text go to an account.
  bool isPrivatePick = false;
};

}  // namespace edgeplus::voices
