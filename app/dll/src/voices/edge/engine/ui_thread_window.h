// ui_thread_window.h — an own message-only window on Edge's UI thread, through
// which the speaker's thread hands over its reports, in order. The channel's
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
#include "voices/edge/engine/speech_report.h"

namespace edgeplus::voices {

class UiThreadWindow {
 public:
  using ReportHandler = std::function<void(const SpeechReport&)>;
  using Task = void (*)();

  // On the UI thread, where `onReport` is called too. Without a window to be had
  // it is closed from the start.
  explicit UiThreadWindow(ReportHandler onReport)
      : onReport_(std::move(onReport)) {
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

  // Any thread; never waits for the UI thread.
  void Post(const SpeechReport& report) {
    const std::scoped_lock lock(lock_);
    if (!window_) {
      return;
    }
    waiting_.push_back(report);
    PostMessageW(window_, kReportMessage, 0, 0);
  }

  // Any thread; never waits. Has the UI thread run `task`, unless the window is
  // closed first.
  void PostTask(Task task) {
    const std::scoped_lock lock(lock_);
    if (window_) {
      PostMessageW(window_, kTaskMessage, 0, ToParameter(task));
    }
  }

  // Off the UI thread: has it run `task` there, and waits for that. Nothing when
  // the window is closed.
  void Run(Task task) {
    constexpr UINT kTimeoutMilliseconds = 5000;
    HWND window = nullptr;
    {
      const std::scoped_lock lock(lock_);
      window = window_;
    }
    if (window) {
      SendMessageTimeoutW(window, kTaskMessage, 0, ToParameter(task),
                          SMTO_BLOCK, kTimeoutMilliseconds, nullptr);
    }
  }

 private:
  static constexpr wchar_t kClassName[] = L"EdgePlusVoices";
  static constexpr UINT kReportMessage = WM_APP;
  static constexpr UINT kTaskMessage = WM_APP + 1;

  // An end makes Edge speak the next text before it returns, so the handler runs
  // without the lock.
  void Deliver() {
    std::vector<SpeechReport> arrived;
    {
      const std::scoped_lock lock(lock_);
      arrived.swap(waiting_);
    }
    for (const SpeechReport& report : arrived) {
      onReport_(report);
    }
  }

  static LRESULT CALLBACK WindowProcedure(HWND window, UINT message,
                                          WPARAM wparam, LPARAM lparam) {
    switch (message) {
      case kReportMessage: {
        auto* self = FromParameter<UiThreadWindow*>(
            GetWindowLongPtrW(window, GWLP_USERDATA));
        self->Deliver();
        return 0;
      }
      case kTaskMessage: {
        FromParameter<Task>(lparam)();
        return 0;
      }
      default: {
        return DefWindowProcW(window, message, wparam, lparam);
      }
    }
  }

  ReportHandler onReport_;
  std::mutex lock_;
  // Null once closed.
  HWND window_ = nullptr;
  std::vector<SpeechReport> waiting_;
};

}  // namespace edgeplus::voices
