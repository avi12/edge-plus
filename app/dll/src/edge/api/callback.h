// callback.h — a function of ours as a base::OnceCallback that Edge can hold.
#pragma once
#include <cstdint>
#include <functional>
#include <memory>
#include <utility>
#include "core/address.h"
#include "edge/api/binding.h"
#include "edge/api/in_flight.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

// `argument` is what Edge passes, when the callback's type has one: a number, or
// the address of anything larger. It means nothing for a base::OnceClosure.
using CallbackBody = std::function<void(void* argument)>;

// A BindState we lay out ourselves (Edge only ever calls its invoke and
// destructor slots), holding the function to run. Edge destroys it exactly once,
// run or not.
struct CallbackState {
  alignas(8) uint8_t
      bindStateBase[edge155::off::BINDSTATE_first_bound_argument] = {};
  CallbackBody body;
};

inline void __fastcall InvokeCallback(void* bindState, void* argument) {
  static_cast<CallbackState*>(bindState)->body(argument);
}

// Edge hands back the state MakeCallback released to it: own it again, and let
// the owner free it.
inline void __fastcall DestroyCallback(const void* bindState) {
  {
    const std::unique_ptr<const CallbackState> state{
        static_cast<const CallbackState*>(bindState)};
  }
  g_liveCallbacks--;
}

// The callback that runs `body` on the thread Edge runs it on, to hand to Edge:
// Edge owns it from here and frees it through DestroyCallback.
[[nodiscard]] inline const void* MakeCallback(CallbackBody body) {
  auto state = std::make_unique<CallbackState>();
  using BaseCtor = void*(__fastcall*)(void*, void*, void*);
  Callable<BaseCtor>(edge155::rva::BindStateBase_ctor)(
      state.get(), PointerCast<void*>(InvokeCallback),
      PointerCast<void*>(DestroyCallback));
  state->body = std::move(body);
  g_liveCallbacks++;
  return state.release();
}

}  // namespace edgeplus::edge
