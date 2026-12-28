// remote_debugging.h — while the panel's switch is on, Edge's "Allow remote
// debugging?" dialog carries "Allow this session" (debugging_button.h). Nothing
// is allowed until it is clicked; from then on the apps that ask are let in
// without a dialog, until the session ends (debugging_session.h) or the switch
// goes off.
//
// Edge asks per connecting app (chrome://inspect#remote-debugging), through
// ChromeDevToolsManagerDelegate::AcceptDebugging, whose callback the dialog's
// buttons run. The switch is read from the config file as each question comes,
// never cached: an Edge with no window left gets no config apply, and must not
// go on allowing after the switch went off. UI thread only.
#pragma once
#include <windows.h>
#include <commctrl.h>
#include <algorithm>
#include <vector>
#include "core/address.h"
#include "core/shared/config.h"
#include "core/log.h"
#include "edge/api/binding.h"
#include "edge/api/window/debugging_prompt.h"
#include "permissions/debugging_button.h"
#include "permissions/debugging_session.h"

namespace edgeplus::remote_debugging {

inline constexpr UINT_PTR kSubclassId = 0x45504442;  // "EPDB"

// A dialog now open: its window, Edge's object that answers it, and our button
// while the switch is on.
struct Prompt {
  HWND dialog;
  void* controller;
  HWND button;
};

// Never destroyed: a global with a destructor would run during DLL teardown, in
// no certain order (the Google style's static storage rule).
[[nodiscard]] inline std::vector<Prompt>& Prompts() {
  static auto& prompts = *new std::vector<Prompt>();
  return prompts;
}

[[nodiscard]] inline bool IsOffered() {
  config::Wire wire{};
  const bool isLoaded = config::LoadFromFile(&wire);
  return isLoaded && wire.remoteDebuggingActive != 0;
}

inline std::vector<Prompt>::iterator FindByDialog(HWND dialog) {
  return std::ranges::find(Prompts(), dialog, &Prompt::dialog);
}

inline void RemoveButton(Prompt& prompt) {
  if (prompt.button) {
    DestroyWindow(prompt.button);
    prompt.button = nullptr;
  }
}

inline LRESULT CALLBACK DialogProcedure(HWND dialog, UINT message,
                                        WPARAM wparam, LPARAM lparam,
                                        UINT_PTR subclassId, DWORD_PTR data);

// The dialog is answered or gone: its controller must not be used again.
inline void Forget(std::vector<Prompt>::iterator prompt) {
  RemoveButton(*prompt);
  RemoveWindowSubclass(prompt->dialog, DialogProcedure, kSubclassId);
  Prompts().erase(prompt);
}

inline LRESULT CALLBACK DialogProcedure(HWND dialog, UINT message,
                                        WPARAM wparam, LPARAM lparam, UINT_PTR,
                                        DWORD_PTR) {
  const bool isGone = message == WM_NCDESTROY;
  if (isGone) {
    const auto prompt = FindByDialog(dialog);
    const bool isKnown = prompt != Prompts().end();
    if (isKnown) {
      Forget(prompt);
    }
    return DefSubclassProc(dialog, message, wparam, lparam);
  }
  const LRESULT result = DefSubclassProc(dialog, message, wparam, lparam);
  const bool hasMoved =
      message == WM_WINDOWPOSCHANGED || message == WM_SHOWWINDOW;
  if (hasMoved) {
    // Found after Edge handled the message, which may have closed the dialog.
    const auto prompt = FindByDialog(dialog);
    const bool hasButton =
        prompt != Prompts().end() && prompt->button != nullptr;
    if (hasButton) {
      debugging_button::Follow(prompt->button, dialog);
    }
  }
  return result;
}

using Answer_t = void(__fastcall*)(void*, int32_t);
inline constinit Answer_t o_answer = nullptr;
// Every way the dialog is answered ends here, and Edge frees the controller.
inline void __fastcall h_answer(void* controller, int32_t result) {
  const auto prompt =
      std::ranges::find(Prompts(), controller, &Prompt::controller);
  const bool isKnown = prompt != Prompts().end();
  if (isKnown) {
    Forget(prompt);
  }
  o_answer(controller, result);
}

inline void AllowForSession(HWND dialog) {
  const auto prompt = FindByDialog(dialog);
  const bool canAllow = prompt != Prompts().end() && IsOffered();
  if (!canAllow) {
    return;
  }
  debugging_session::Begin();
  Log("[debugging] allowed for this session");
  // Through the hooked entry, so h_answer forgets the dialog first.
  edge::AnswerPrompt(prompt->controller, edge::ConnectionResult::kAllow);
}

inline void AddButton(Prompt& prompt) {
  if (!prompt.button) {
    prompt.button = debugging_button::Create(prompt.dialog, AllowForSession);
  }
}

inline BOOL CALLBACK CollectWindow(HWND window, LPARAM lparam) {
  FromParameter<std::vector<HWND>*>(lparam)->push_back(window);
  return TRUE;
}

[[nodiscard]] inline std::vector<HWND> ThreadWindows() {
  std::vector<HWND> windows;
  EnumThreadWindows(GetCurrentThreadId(), CollectWindow, ToParameter(&windows));
  return windows;
}

// The dialog's constructor shows it, so its window is the owned one that was not
// there before.
using PromptConstructor_t = void*(__fastcall*)(void*, void*, void**);
inline constinit PromptConstructor_t o_prompt_constructor = nullptr;
inline void* __fastcall h_prompt_constructor(void* controller, void* browser,
                                             void** callback) {
  const std::vector<HWND> before = ThreadWindows();
  void* constructed = o_prompt_constructor(controller, browser, callback);
  for (HWND window : ThreadWindows()) {
    const bool isNewDialog =
        std::ranges::find(before, window) == before.end() &&
        GetWindow(window, GW_OWNER) != nullptr &&
        IsWindowVisible(window) != FALSE;
    if (!isNewDialog) {
      continue;
    }
    Prompts().push_back({window, controller, nullptr});
    SetWindowSubclass(window, DialogProcedure, kSubclassId, 0);
    if (IsOffered()) {
      AddButton(Prompts().back());
    }
    return constructed;
  }
  Log("[debugging] the dialog's window was not found");
  return constructed;
}

using AcceptDebugging_t = void(__fastcall*)(void*, void**);
inline constinit AcceptDebugging_t o_accept_debugging = nullptr;
inline void __fastcall h_accept_debugging(void* delegate, void** callback) {
  const bool isAllowed = debugging_session::IsOpen() && IsOffered();
  if (!isAllowed) {
    o_accept_debugging(delegate, callback);
    return;
  }
  Log("[debugging] allowed without asking");
  edge::AnswerConnection(callback, edge::ConnectionResult::kAllow);
}

// The switch, applied to the dialogs already open. Off also ends the session's
// allowance, so Edge asks again.
inline void ApplyConfig(const config::Wire& wire) {
  const bool isActive = wire.remoteDebuggingActive != 0;
  if (!isActive) {
    debugging_session::End();
  }
  for (Prompt& prompt : Prompts()) {
    if (isActive) {
      AddButton(prompt);
    } else {
      RemoveButton(prompt);
    }
  }
}

// Before unload, on the UI thread.
inline void Remove() {
  while (!Prompts().empty()) {
    Forget(Prompts().begin());
  }
  debugging_session::End();
  debugging_button::Unregister();
}

// The detours stay installed (hooks.h). Not split hooks: config_apply.h
// re-enables them after it disables the split's.
inline void EnableHooks() {
  edge::EnableHookAt(
      edge155::rva::ChromeDevToolsManagerDelegate_AcceptDebugging);
  edge::EnableHookAt(edge155::rva::DebuggingPrompt_Constructor);
  edge::EnableHookAt(edge155::rva::DebuggingPrompt_Answer);
}

}  // namespace edgeplus::remote_debugging
