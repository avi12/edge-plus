// io_thread.h — running a function of ours on the browser process's IO thread,
// where Edge keeps its audio and media streams.
#pragma once
#include <cstdint>
#include <functional>
#include <utility>
#include "edge/api/binding.h"
#include "edge/api/callback.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

// The base::SingleThreadTaskRunner of the IO thread. Edge keeps it until its
// process ends; the reference it is given with is kept too. UI thread only.
[[nodiscard]] inline void* IoTaskRunner() {
  static constinit void* runner = nullptr;
  if (!runner) {
    using RunnerFn = void**(__fastcall*)(void**, int32_t);
    Callable<RunnerFn>(edge155::rva::BrowserThread_GetTaskRunnerForThread)(
        &runner, edge155::off::BROWSERTHREAD_io);
  }
  return runner;
}

// Runs `task` there soon. On the UI thread, once Edge has its threads.
inline void RunOnIoThread(std::function<void()> task) {
  const void* runner = IoTaskRunner();
  if (!runner) {
    return;
  }
  // base::Location: only names the caller in traces, and may name nobody.
  alignas(16) const uint8_t nowhere[edge155::off::Location_size] = {};
  const void* closure = MakeCallback([task = std::move(task)](const void*) {
    task();
  });
  using PostFn = bool(__fastcall*)(const void*, const void*, const void**);
  Callable<PostFn>(edge155::rva::TaskRunner_PostTask)(runner, nowhere,
                                                      &closure);
}

}  // namespace edgeplus::edge
