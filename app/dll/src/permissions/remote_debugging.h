// remote_debugging.h — "Allow remote debugging?" answered with Allow while the
// panel's switch is on. The panel never saves that switch and turns it off when
// Edge closes, so the allowance lasts one Edge session.
//
// Edge asks per connecting app (chrome://inspect#remote-debugging), through
// ChromeDevToolsManagerDelegate::AcceptDebugging, whose callback the dialog's
// buttons run. The switch is read from the config file as each question comes,
// never cached: an Edge with no window left gets no config apply, and must not
// go on allowing after the panel turned the switch off.
#pragma once
#include "core/config.h"
#include "core/log.h"
#include "edge/api/binding.h"
#include "edge/api/debugging_prompt.h"

namespace edgeplus::remote_debugging {

[[nodiscard]] inline bool IsAllowed() {
  config::Wire wire{};
  const bool isLoaded = config::LoadFromFile(&wire);
  return isLoaded && wire.remoteDebuggingAllowed != 0;
}

using AcceptDebugging_t = void(__fastcall*)(void*, void**);
inline constinit AcceptDebugging_t o_accept_debugging = nullptr;
inline void __fastcall h_accept_debugging(void* delegate, void** callback) {
  if (!IsAllowed()) {
    o_accept_debugging(delegate, callback);
    return;
  }
  Log("[debugging] allowed without asking");
  edge::AnswerConnection(callback, edge::ConnectionResult::kAllow);
}

// The detour stays installed (hooks.h). Not a split hook: config_apply.h
// re-enables it after it disables the split's.
inline void EnableHooks() {
  edge::EnableHookAt(
      edge155::rva::ChromeDevToolsManagerDelegate_AcceptDebugging);
}

}  // namespace edgeplus::remote_debugging
