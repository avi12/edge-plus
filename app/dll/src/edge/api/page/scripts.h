// scripts.h — running JavaScript in a page's frame, with or without an answer.
#pragma once
#include <cstdint>
#include <functional>
#include <string>
#include <string_view>
#include <utility>
#include "edge/api/binding.h"
#include "edge/api/callback.h"
#include "edge/api/strings.h"
#include "edge/api/page/web_contents.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

// What a finished script handed back: its string result, or nothing when the
// script returned something else (or threw).
struct ScriptResult {
  bool isString = false;
  std::string text;
};
using ScriptDone = std::function<void(const ScriptResult&)>;

// Hand `utf8Script` to Edge to run in `frame`, in isolated world `worldId`
// (ours unless named), with `callbackSlot` as the callback Edge calls (null
// for none).
inline void ExecuteScriptInFrame(const void* frame, std::string_view utf8Script,
                                 const void** callbackSlot,
                                 int worldId = edge155::off::kScriptWorldId) {
  const OwnedU16String script(utf8Script);
  using ExecuteFn =
      void(__fastcall*)(const void*, const U16String*, const void**, int);
  Callable<ExecuteFn>(
      edge155::rva::RenderFrameHostImpl_ExecuteJavaScriptInIsolatedWorld)(
      frame, &script.text, callbackSlot, worldId);
}

// The callback that passes `done` a script's string result on the UI thread: a
// base::OnceCallback<void(base::Value)>. Null (no callback) for an empty `done`.
[[nodiscard]] inline const void* MakeScriptCallback(ScriptDone done) {
  if (!done) {
    return nullptr;
  }
  return MakeCallback([done = std::move(done)](const void* value) {
    ScriptResult result;
    const uint8_t variantIndex =
        value ? Field<uint8_t>(value, edge155::off::VALUE_variant_index) : 0;
    result.isString = variantIndex == edge155::off::VALUE_string_index;
    if (result.isString) {
      result.text = StdStringText(value);
    }
    done(result);
  });
}

// Run `utf8Script` in `frame`, in our isolated world, and pass `done` the
// script's string result on the UI thread later (pass an empty `done` to not
// wait).
inline bool RunScriptInFrame(const void* frame, const std::string& utf8Script,
                             ScriptDone done) {
  if (!frame) {
    return false;
  }
  const void* callbackSlot = MakeScriptCallback(std::move(done));
  ExecuteScriptInFrame(frame, utf8Script, &callbackSlot);
  return true;
}

// Run `utf8Script` in the live `frame`, in isolated world `worldId`, and never
// wait for an answer: no callback is built, so this needs no BindStateBase.
inline void RunScriptUnansweredInFrame(const void* frame,
                                       std::string_view utf8Script,
                                       int worldId) {
  const void* noCallback = nullptr;
  ExecuteScriptInFrame(frame, utf8Script, &noCallback, worldId);
}

// The same in the page's main frame, in our own world unless named.
inline bool RunScriptUnanswered(void* webContents, std::string_view utf8Script,
                                int worldId = edge155::off::kScriptWorldId) {
  const void* frame = LiveMainFrame(webContents);
  if (!frame) {
    return false;
  }
  RunScriptUnansweredInFrame(frame, utf8Script, worldId);
  return true;
}

// Whether Edge allows a script in the frame's own (main) world: in a WebUI page
// always, in any page once Edge itself has put a script in one.
[[nodiscard]] inline bool CanRunInMainWorld(const void* frame) {
  using CanExecuteFn = bool(__fastcall*)(const void*);
  return Callable<CanExecuteFn>(
      edge155::rva::RenderFrameHostImpl_CanExecuteJavaScript)(frame);
}

// Run `utf8Script` in the own (main) world of the live `frame`, never waiting
// for an answer. False when Edge does not allow it there: ExecuteJavaScript
// CHECKs that and would bring Edge down.
inline bool RunMainWorldScriptUnansweredInFrame(const void* frame,
                                                std::string_view utf8Script) {
  if (!CanRunInMainWorld(frame)) {
    return false;
  }
  const OwnedU16String script(utf8Script);
  const void* noCallback = nullptr;
  using ExecuteFn =
      void(__fastcall*)(const void*, const U16String*, const void**);
  Callable<ExecuteFn>(edge155::rva::RenderFrameHostImpl_ExecuteJavaScript)(
      frame, &script.text, &noCallback);
  return true;
}

// The same in the page's main frame.
inline bool RunMainWorldScriptUnanswered(void* webContents,
                                         std::string_view utf8Script) {
  const void* frame = LiveMainFrame(webContents);
  return frame != nullptr &&
         RunMainWorldScriptUnansweredInFrame(frame, utf8Script);
}

inline bool RunScript(void* webContents, const std::string& utf8Script,
                      ScriptDone done) {
  return RunScriptInFrame(LiveMainFrame(webContents), utf8Script,
                          std::move(done));
}

}  // namespace edgeplus::edge
