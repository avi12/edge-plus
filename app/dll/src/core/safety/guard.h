// guard.h — runs one feature's apply step so a fault inside Edge's code cannot
// take the browser down: the access violation is caught, logged, and the feature
// is switched off for the rest of the process (availability.h), leaving the
// others running.
#pragma once
#include <windows.h>
#include <cstdint>
#include "core/log.h"
#include "edge/resolve/availability.h"

namespace edgeplus::guard {

namespace detail {

// No C++ object with a destructor may live in a function that holds __try, so
// the step comes in as a plain function pointer.
inline bool RunProtected(void (*step)(void*), void* context) {
  __try {
    step(context);
    return true;
  } __except (EXCEPTION_EXECUTE_HANDLER) {
    return false;
  }
}

}  // namespace detail

// Runs `step` unless `feature` is stood down (availability.h): it was never on
// in this process, so there is nothing to undo, and running would call into code
// this build could not place. A fault stands `feature` down. Returns whether
// the step ran to the end.
template <class Step>
inline bool Run(edge155::signatures::Feature feature, const char* name,
                Step step) {
  if (!availability::IsAvailable(feature)) {
    return false;
  }
  const bool isFinished = detail::RunProtected(
      [](void* context) {
        (*static_cast<Step*>(context))();
      },
      &step);
  if (isFinished) {
    return true;
  }
  availability::g_features = static_cast<uint16_t>(
      availability::g_features & ~edge155::signatures::BitOf(feature));
  Log("[guard] %s faulted inside Edge; switched off until Edge restarts", name);
  return false;
}

}  // namespace edgeplus::guard
