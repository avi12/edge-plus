// mojo_objects.h — the mojo objects a client of Edge's network service holds: a
// receiver of an interface implemented here, and one end of a data pipe that
// says when it is ready. UI thread only, like all they call.
#pragma once
#include <array>
#include <cstdint>
#include <functional>
#include <string>
#include <string_view>
#include <utility>
#include "core/address.h"
#include "edge/api/binding.h"
#include "edge/api/callback.h"
#include "edge/api/memory.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

using MojoHandle = uintptr_t;

enum class MojoResult : uint32_t {
  kOk = 0,
  // Nothing more will come: the other end closed and the pipe is empty.
  kFailedPrecondition = 9,
  kShouldWait = 17
};

inline void CloseMojoHandle(MojoHandle handle) {
  using CloseFn = MojoResult(__fastcall*)(MojoHandle);
  Callable<CloseFn>(edge155::rva::MojoClose)(handle);
}

// A mojo::PendingRemote or PendingReceiver, before one end of the pipe is bound.
struct PendingMojoPipe {
  alignas(8) uint8_t state[edge155::off::MojoPendingState_size] = {};
};

// A mojo::Receiver: calls the interface at `implementation` (a C++ object whose
// vtable is the interface's) for each message that arrives. None arrives once
// it is gone.
class MojoReceiver {
 public:
  MojoReceiver(uintptr_t stubVtable, void* implementation)
      : object_{.stubVtable = At(stubVtable),
                .implementation = implementation} {
    using CtorFn = void*(__fastcall*)(void*);
    Callable<CtorFn>(edge155::rva::BindingStateBase_ctor)(&object_);
  }
  ~MojoReceiver() {
    using CallFn = void(__fastcall*)(void*);
    Callable<CallFn>(edge155::rva::BindingStateBase_Close)(&object_);
    Callable<CallFn>(edge155::rva::BindingStateBase_dtor)(&object_);
  }
  MojoReceiver(const MojoReceiver&) = delete;
  MojoReceiver& operator=(const MojoReceiver&) = delete;
  MojoReceiver(MojoReceiver&&) = delete;
  MojoReceiver& operator=(MojoReceiver&&) = delete;

  [[nodiscard]] void* Get() {
    return &object_;
  }
  [[nodiscard]] void* Stub() {
    return &object_.stubVtable;
  }

  // Runs `body` once if the other end goes away. On a bound receiver.
  void OnDisconnect(std::function<void()> body) {
    const void* closure = MakeCallback([body = std::move(body)](const void*) {
      body();
    });
    using SetFn = void(__fastcall*)(void*, const void**);
    Callable<SetFn>(
        edge155::rva::BindingStateBase_set_connection_error_handler)(&object_,
                                                                     &closure);
  }

 private:
  struct Object {
    alignas(8) uint8_t bindingState[edge155::off::BindingStateBase_size] = {};
    const void* stubVtable = nullptr;
    void* implementation = nullptr;
  };
  Object object_;
};

// What a data pipe's end waits for (MOJO_HANDLE_SIGNAL_*).
enum class PipeSignal : uint32_t {
  kReadable = 1,
  kWritable = 2
};

// One end of a mojo data pipe, closed with this object, and the
// mojo::SimpleWatcher on it.
class WatchedDataPipe {
 public:
  // `whenReady` runs each time NotifyWhenReady() asked and the pipe can be read
  // (written), or never can again.
  WatchedDataPipe(MojoHandle handle, PipeSignal signal,
                  std::function<void()> whenReady)
      : handle_(handle) {
    // enum class SimpleWatcher::ArmingPolicy.
    constexpr int32_t kManual = 1;
    // MOJO_TRIGGER_CONDITION_SIGNALS_SATISFIED.
    constexpr uint32_t kOnceSatisfied = 1;
    // base::Location: only names the caller in traces, and may name nobody.
    alignas(16) const uint8_t nowhere[edge155::off::Location_size] = {};
    using MakeFn = void**(__fastcall*)(void**, const void*, const int32_t*);
    Callable<MakeFn>(edge155::rva::SimpleWatcher_MakeUnique)(&watcher_, nowhere,
                                                             &kManual);
    const void* callback =
        MakeCallback([whenReady = std::move(whenReady)](const void*) {
          whenReady();
        });
    using WatchFn = MojoResult(__fastcall*)(void*, MojoHandle, PipeSignal,
                                            uint32_t, const void*);
    Callable<WatchFn>(edge155::rva::SimpleWatcher_Watch)(
        watcher_, handle_, signal, kOnceSatisfied, callback);
  }
  ~WatchedDataPipe() {
    using DtorFn = void(__fastcall*)(void*);
    Callable<DtorFn>(edge155::rva::SimpleWatcher_dtor)(watcher_);
    EdgeDelete(watcher_);
    CloseMojoHandle(handle_);
  }
  WatchedDataPipe(const WatchedDataPipe&) = delete;
  WatchedDataPipe& operator=(const WatchedDataPipe&) = delete;
  WatchedDataPipe(WatchedDataPipe&&) = delete;
  WatchedDataPipe& operator=(WatchedDataPipe&&) = delete;

  void NotifyWhenReady() {
    using ArmFn = void(__fastcall*)(void*);
    Callable<ArmFn>(edge155::rva::SimpleWatcher_ArmOrNotify)(watcher_);
  }

  // Gives `take` what the pipe holds, a piece at a time, and no more than one
  // turn's worth: kOk when there may be more, kShouldWait once it is empty, any
  // other result when nothing more will come.
  template <class Take>
  [[nodiscard]] MojoResult ReadSome(const Take& take) {
    using ReadFn =
        MojoResult(__fastcall*)(MojoHandle, const void*, char*, uint32_t*);
    const auto read = Callable<ReadFn>(edge155::rva::MojoReadData);
    std::array<char, kReadSize> piece{};
    for (size_t iPiece = 0; iPiece < kPiecesPerTurn; iPiece++) {
      auto size = static_cast<uint32_t>(piece.size());
      const MojoResult result = read(handle_, nullptr, piece.data(), &size);
      const bool isRead = result == MojoResult::kOk;
      if (!isRead) {
        return result;
      }
      take(std::string_view(piece.data(), size));
    }
    return MojoResult::kOk;
  }

  // Puts in what fits of `bytes` and takes it off their start: kOk when that was
  // some, kShouldWait when the pipe is full, any other result when it is closed.
  [[nodiscard]] MojoResult WriteSome(std::string& bytes) const {
    using WriteFn = MojoResult(__fastcall*)(MojoHandle, const char*, uint32_t*,
                                            const void*);
    auto size = static_cast<uint32_t>(bytes.size());
    const MojoResult result = Callable<WriteFn>(edge155::rva::MojoWriteData)(
        handle_, bytes.data(), &size, nullptr);
    const bool isWritten = result == MojoResult::kOk;
    if (isWritten) {
      bytes.erase(0, size);
    }
    return result;
  }

 private:
  static constexpr size_t kReadSize = size_t{16} * 1024;
  static constexpr size_t kPiecesPerTurn = 16;

  MojoHandle handle_;
  void* watcher_ = nullptr;
};

}  // namespace edgeplus::edge
