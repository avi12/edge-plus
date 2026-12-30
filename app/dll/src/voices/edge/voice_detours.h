// voice_detours.h — the detours of our voices (online_voices.h): Edge's
// three getters of its reader script, and what its speech controller does with
// an utterance. Everything that is not marked as ours passes to Edge untouched.
//
// The controller calls the extension engine's Stop, Pause and Resume directly,
// past its vtable, so those are hooked where they are.
#pragma once
#include <algorithm>
#include <array>
#include <cstddef>
#include <span>
#include "edge/api/binding.h"
#include "edge/api/in_flight.h"
#include "edge/api/strings.h"
#include "edge/offsets.h"
#include "edge/resolve/availability.h"
#include "voices/edge/pages/page_bridge.h"
#include "voices/edge/pages/profile_end.h"
#include "voices/edge/online_voices.h"
#include "voices/edge/engine/voice_engine.h"
#include "voices/edge/output/output_detours.h"
#include "voices/edge/providers/box_detours.h"

namespace edgeplus::voices {

// Each fills the std::string it is given and returns it.
using GetReaderScript_t = void*(__fastcall*)(void*);
inline constinit GetReaderScript_t o_web_script = nullptr;
inline constinit GetReaderScript_t o_pdf_script = nullptr;
inline constinit GetReaderScript_t o_reading_view_script = nullptr;

inline void* __fastcall h_web_script(void* script) {
  const edge::RunningDetour running;
  o_web_script(script);
  AddPrelude(script);
  return script;
}
inline void* __fastcall h_pdf_script(void* script) {
  const edge::RunningDetour running;
  o_pdf_script(script);
  AddPrelude(script);
  return script;
}
inline void* __fastcall h_reading_view_script(void* script) {
  const edge::RunningDetour running;
  o_reading_view_script(script);
  AddPrelude(script);
  return script;
}

// `owner` is the std::unique_ptr<TtsUtterance> these two take over.
using TakeUtterance_t = void(__fastcall*)(void*, void**);
inline constinit TakeUtterance_t o_speak_now = nullptr;
inline constinit TakeUtterance_t o_preload = nullptr;

inline void __fastcall h_speak_now(void* controller, void** owner) {
  const edge::RunningDetour running;
  if (IsMarked(*owner)) {
    SpeakMarked(controller, owner);
    return;
  }
  o_speak_now(controller, owner);
}
inline void __fastcall h_preload(void* controller, void** owner) {
  const edge::RunningDetour running;
  if (IsMarked(*owner)) {
    PreloadMarked(controller, owner);
    return;
  }
  o_preload(controller, owner);
}

// The browser context can be null: its profile is going away.
using EngineCommand_t = void(__fastcall*)(void*, void*, const void*);
inline constinit EngineCommand_t o_stop = nullptr;
inline constinit EngineCommand_t o_pause = nullptr;
inline constinit EngineCommand_t o_resume = nullptr;

// Gives `command` to our engine when `engineId`, a std::string, names it.
// Whether it did.
inline bool RunIfOurs(const void* engineId, void (VoiceEngine::*command)()) {
  const bool isOurs = IsOurEngine(edge::LibcxxStringCharacters<char>(engineId));
  const bool shouldRun = isOurs && g_engine != nullptr;
  if (shouldRun) {
    (g_engine->*command)();
  }
  return isOurs;
}

inline void __fastcall h_stop(void* engine, void* browserContext,
                              const void* engineId) {
  const edge::RunningDetour running;
  if (!RunIfOurs(engineId, &VoiceEngine::Stop)) {
    o_stop(engine, browserContext, engineId);
  }
}
inline void __fastcall h_pause(void* engine, void* browserContext,
                               const void* engineId) {
  const edge::RunningDetour running;
  if (!RunIfOurs(engineId, &VoiceEngine::Pause)) {
    o_pause(engine, browserContext, engineId);
  }
}
inline void __fastcall h_resume(void* engine, void* browserContext,
                                const void* engineId) {
  const edge::RunningDetour running;
  if (!RunIfOurs(engineId, &VoiceEngine::Resume)) {
    o_resume(engine, browserContext, engineId);
  }
}

inline constexpr size_t kHookCount = 8;
inline std::array<edge::HookSite, kHookCount> HookSites() {
  return {
      edge::HookAt(edge155::rva::LearningTools_GetReadAloudWebScript,
                   h_web_script, &o_web_script),
      edge::HookAt(edge155::rva::LearningTools_GetReadAloudPdfScript,
                   h_pdf_script, &o_pdf_script),
      edge::HookAt(edge155::rva::LearningTools_GetReadingViewScript,
                   h_reading_view_script, &o_reading_view_script),
      edge::HookAt(edge155::rva::TtsControllerImpl_SpeakNow, h_speak_now,
                   &o_speak_now),
      edge::HookAt(edge155::rva::TtsControllerImpl_Preload, h_preload,
                   &o_preload),
      edge::HookAt(edge155::rva::TtsExtensionEngine_Stop, h_stop, &o_stop),
      edge::HookAt(edge155::rva::TtsExtensionEngine_Pause, h_pause, &o_pause),
      edge::HookAt(edge155::rva::TtsExtensionEngine_Resume, h_resume,
                   &o_resume)};
}

// Hooks that only `features` need: skipped once all of those stood down, and a
// failure stands them all down.
inline void InstallOptional(
    std::span<const edge155::signatures::Feature> features,
    std::span<const edge::HookSite> sites, const char* name) {
  const bool isNeeded =
      std::ranges::any_of(features, availability::IsAvailable);
  if (!isNeeded) {
    return;
  }
  const bool isInstalled = edge::InstallHooks(sites, name);
  if (!isInstalled) {
    std::ranges::for_each(features, availability::StandDown);
  }
}

// Every hook or no voice: a script that marks texts without the hooks that take
// them would have Microsoft read what one of ours was picked for. They stay on
// with the voices switched off, to refuse a text a reader marked just before.
inline void Install() {
  using edge155::signatures::Feature;
  const bool isInstalled = edge::InstallHooks(HookSites(), "read aloud voices");
  if (!isInstalled) {
    availability::StandDown(Feature::kGoogleVoices);
    std::ranges::for_each(service_pages::kPageFeatures,
                          availability::StandDown);
    availability::StandDown(Feature::kVoiceProviders);
    availability::StandDown(Feature::kAudioOutput);
    return;
  }
  // No Claude or ChatGPT without this one; Google's voices need no page.
  InstallOptional(service_pages::kPageFeatures,
                  service_pages::ProfileEndSites(), "the voices' pages");
  // Without these the box has no list of ours: the voices of all are in one.
  InstallOptional(std::array{Feature::kVoiceProviders}, BoxHookSites(),
                  "voice providers");
  // Without these the user can't choose where the voices are heard.
  InstallOptional(std::array{Feature::kAudioOutput}, OutputHookSites(),
                  "audio output");
}

}  // namespace edgeplus::voices
