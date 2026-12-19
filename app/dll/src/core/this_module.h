// this_module.h — the DLL's own module handle, which owns the window classes
// it registers.
#pragma once
#include <windows.h>
#include "core/address.h"

namespace edgeplus {

inline HINSTANCE ThisModule() {
  HMODULE thisModule = nullptr;
  GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                         GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                     PointerCast<LPCWSTR>(&ThisModule), &thisModule);
  return thisModule;
}

}  // namespace edgeplus
