// output_detours.h — the detours by which Edge's own voices start on the chosen
// device: as a page is about to play its first sound, and as Windows' voices are
// about to speak.
#pragma once
#include <array>
#include <cstdint>
#include "edge/api/binding.h"
#include "edge/api/in_flight.h"
#include "edge/offsets.h"
#include "voices/edge/output/edge_voices_output.h"

namespace edgeplus::voices {

using CreateStreamFactory_t = void(__fastcall*)(void*, void*);
inline constinit CreateStreamFactory_t o_create_stream_factory = nullptr;

inline void __fastcall h_create_stream_factory(void* frame, void* receiver) {
  const edge::RunningDetour running;
  RouteFrame(frame);
  o_create_stream_factory(frame, receiver);
}

// The language, the voice's name, the parameters, what is called once it speaks,
// and the text.
using ProcessSpeech_t = void(__fastcall*)(void*, int32_t, const void*,
                                          const void*, const void*, void*,
                                          const void*);
inline constinit ProcessSpeech_t o_process_speech = nullptr;

inline void __fastcall h_process_speech(void* worker, int32_t utteranceId,
                                        const void* language,
                                        const void* voiceName,
                                        const void* parameters, void* onStarted,
                                        const void* text) {
  const edge::RunningDetour running;
  RouteWindowsVoices(
      edge::Field<void*>(worker, edge155::off::TTSWORKER_speech_object));
  o_process_speech(worker, utteranceId, language, voiceName, parameters,
                   onStarted, text);
}

inline std::array<edge::HookSite, 2> OutputHookSites() {
  return {edge::HookAt(
              edge155::rva::RenderFrameHostImpl_CreateAudioOutputStreamFactory,
              h_create_stream_factory, &o_create_stream_factory),
          edge::HookAt(edge155::rva::TtsBackgroundWorker_ProcessSpeech,
                       h_process_speech, &o_process_speech)};
}

}  // namespace edgeplus::voices
