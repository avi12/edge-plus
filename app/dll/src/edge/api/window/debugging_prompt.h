// debugging_prompt.h — answering Edge's "Allow remote debugging?" question: the
// base::OnceCallback AcceptDebugging is handed, run and released the way the
// dialog's own result handler does it.
#pragma once
#include <cstdint>
#include "edge/api/binding.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

// content::DevToolsManagerDelegate::AcceptConnectionResult.
enum class ConnectionResult : int32_t {
  kDeny = 0,
  kAllow = 1,
};

// `callback` points at the OnceCallback, which is one BindState pointer. Taking
// it out first leaves the caller's copy empty, as a move does.
inline void AnswerConnection(void** callback, ConnectionResult result) {
  void* bindState = *callback;
  if (!bindState) {
    return;
  }
  *callback = nullptr;
  using Invoke_t = void(__fastcall*)(void*, int32_t);
  const auto invoke = reinterpret_cast<Invoke_t>(
      Field<void*>(bindState, edge155::off::BIND_STATE_invoke));
  invoke(bindState, static_cast<int32_t>(result));
  Callable<void(__fastcall*)(void**)>(edge155::rva::CallbackHolder_Release)(
      &bindState);
}

// The dialog's own answer, which its buttons call: runs the callback, closes the
// dialog and frees the controller.
inline void AnswerPrompt(void* controller, ConnectionResult result) {
  Callable<void(__fastcall*)(void*, int32_t)>(
      edge155::rva::DebuggingPrompt_Answer)(controller,
                                            static_cast<int32_t>(result));
}

}  // namespace edgeplus::edge
