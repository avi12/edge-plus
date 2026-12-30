// ui_thread_window.h — an own message-only window on Edge's UI thread, through
// which other threads have something done there, in the order they asked. The channel's
// window (core/shared/channel.h) would lose what is still posted when that window
// closes, and Read Aloud waits for ever for an end that never comes.
#pragma once
#include <windows.h>
#include <functional>
#include <mutex>
#include <utility>
#include <vector>
#include "core/address.h"
#include "core/this_module.h"

namespace edgeplus::voices {

class UiThreadWindow {
 public:
  using Task = std::function<void()>;

  // On the UI thread. Without a window to be had it is closed from the start.
  UiThreadWindow() {
    WNDCLASSEXW windowClass{sizeof(windowClass)};
    windowClass.lpfnWndProc = WindowProcedure;
    windowClass.hInstance = ThisModule();
    windowClass.lpszClassName = kClassName;
    RegisterClassExW(&windowClass);  // fails harmlessly if already registered
    window_ =
        CreateWindowExW(0, kClassName, nullptr, 0, 0, 0, 0, 0, HWND_MESSAGE,
                        nullptr, windowClass.hInstance, nullptr);
    if (window_) {
      SetWindowLongPtrW(window_, GWLP_USERDATA, ToParameter(this));
    }
  }

  // Any thread. Only its own thread can destroy the window, so one that is still
  // open loses its procedure, which is about to be unmapped.
  ~UiThreadWindow() {
    if (window_) {
      SetWindowLongPtrW(window_, GWLP_WNDPROC, ToParameter(DefWindowProcW));
    }
  }
  UiThreadWindow(const UiThreadWindow&) = delete;
  UiThreadWindow& operator=(const UiThreadWindow&) = delete;
  UiThreadWindow(UiThreadWindow&&) = delete;
  UiThreadWindow& operator=(UiThreadWindow&&) = delete;

  [[nodiscard]] bool IsOpen() {
    const std::scoped_lock lock(lock_);
    return window_ != nullptr;
  }

  // On the UI thread, before unload: the class would keep pointing into the
  // freed DLL. Nothing is handed over from here on.
  void Close() {
    HWND window = nullptr;
    {
      const std::scoped_lock lock(lock_);
      window = std::exchange(window_, nullptr);
      waiting_.clear();
    }
    if (window) {
      DestroyWindow(window);
      UnregisterClassW(kClassName, ThisModule());
    }
  }

  // Any thread; never waits. Has the UI thread run `task`, unless the window is
  // closed first.
  void Post(Task task) {
    const std::scoped_lock lock(lock_);
    if (!window_) {
      return;
    }
    waiting_.push_back(std::move(task));
    PostMessageW(window_, kWaitingMessage, 0, 0);
  }

  // Off the UI thread: has it run `task` there, and waits for that. Nothing when
  // the window is closed.
  void Run(void (*task)()) {
    constexpr UINT kTimeoutMilliseconds = 5000;
    HWND window = nullptr;
    {
      const std::scoped_lock lock(lock_);
      window = window_;
    }
    if (window) {
      SendMessageTimeoutW(window, kRunMessage, 0, ToParameter(task), SMTO_BLOCK,
                          kTimeoutMilliseconds, nullptr);
    }
  }

 private:
  static constexpr wchar_t kClassName[] = L"EdgePlusVoices";
  static constexpr UINT kWaitingMessage = WM_APP;
  static constexpr UINT kRunMessage = WM_APP + 1;

  // An end makes Edge speak the next text before it returns, so the tasks run
  // without the lock.
  void RunWaiting() {
    std::vector<Task> arrived;
    {
      const std::scoped_lock lock(lock_);
      arrived.swap(waiting_);
    }
    for (const Task& task : arrived) {
      task();
    }
  }

  static LRESULT CALLBACK WindowProcedure(HWND window, UINT message,
                                          WPARAM wparam, LPARAM lparam) {
    switch (message) {
      case kWaitingMessage: {
        auto* self = FromParameter<UiThreadWindow*>(
            GetWindowLongPtrW(window, GWLP_USERDATA));
        self->RunWaiting();
        return 0;
      }
      case kRunMessage: {
        FromParameter<void (*)()>(lparam)();
        return 0;
      }
      default: {
        return DefWindowProcW(window, message, wparam, lparam);
      }
    }
  }

  std::mutex lock_;
  // Null once closed.
  HWND window_ = nullptr;
  std::vector<Task> waiting_;
};

}  // namespace edgeplus::voices
