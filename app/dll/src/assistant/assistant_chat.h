// assistant_chat.h — asking Copilot a question behind the scenes: it goes to the
// side panel's chat page while the panel stays closed (Edge front-loads the
// page when none is alive), then that page is read until the answer stops
// growing. Only when the page cannot take it (the first-use notice, no page)
// does it go through the panel, by the function the page's "Ask Copilot" menu
// runs. Edge has no API that returns the answer, so reading the chat page
// (chat_scripts.h) is ours.
#pragma once
#include <windows.h>
#include <string>
#include <utility>
#include "edge/api/window/browser.h"
#include "edge/api/window/copilot_panel.h"
#include "edge/api/split/split_view.h"
#include "assistant/chat_session.h"
#include "assistant/chat_steps.h"

namespace edgeplus::assistant_chat {

// `onDone` is called later on the UI thread. One question at a time per window:
// a new one replaces the old, whose callback is never called.
inline bool Ask(HWND window, void* mcv, const std::string& prompt,
                DoneFn onDone, NoticeFn onNotice) {
  static unsigned long long nextToken = 1;
  void* browserView = edge::McvBrowserView(mcv);
  void* browser = browserView ? edge::BrowserOf(browserView) : nullptr;
  if (!browser) {
    return false;
  }
  Chat& chat = Chats()[mcv];
  chat.browser = browser;
  chat.window = window;
  chat.token = nextToken++;
  chat.isNeedingUser = false;
  chat.blockedSince = 0;
  chat.resendCount = 0;
  chat.prompt = prompt;
  chat.onDone = std::move(onDone);
  chat.onNotice = std::move(onNotice);
  Dispatch(chat);
  return true;
}

// The ask is over (answered, failed or cancelled): close the side panel if it
// was this ask that opened it, so the page gets its width back.
inline void ReleasePanel(void* mcv) {
  Chat* chat = ChatFor(mcv);
  const bool isForeignChat = (chat == nullptr) || !chat->isOurPanel;
  if (isForeignChat) {
    return;
  }
  chat->isOurPanel = false;
  edge::CloseCopilotPanel(chat->browser);
}

// Without telling anyone (the bar closed, or a new search replaced the
// question). A question the chat already has is stopped, so Copilot does not
// go on writing an answer nobody reads.
inline void Cancel(void* mcv) {
  Chat* chat = ChatFor(mcv);
  const bool isAsking = (chat != nullptr) && chat->phase != Phase::kIdle &&
                        chat->phase != Phase::kStopping;
  if (!isAsking) {
    return;
  }
  const bool isSentToPanel =
      chat->phase == Phase::kWaitingForPanel && !chat->isHeadless;
  const bool isQuestionIn =
      chat->phase == Phase::kWaitingForReply || isSentToPanel;
  chat->phase = isQuestionIn ? Phase::kStopping : Phase::kIdle;
  chat->phaseStartedAt = GetTickCount64();
  chat->nextTryAt = 0;
  // A reading script still out returns to a phase that is over and is dropped
  // without clearing this, which would hold the stop script back.
  chat->isScriptRunning = false;
  chat->onDone = nullptr;
  chat->onNotice = nullptr;
  chat->prompt.clear();
}

inline bool IsAnyStopping() {
  for (const auto& [mcv, chat] : Chats()) {
    const bool isStopping = chat.phase == Phase::kStopping;
    if (isStopping) {
      return true;
    }
  }
  return false;
}

// find_poll.h's timer.
inline void Tick() {
  DropStale();
  const ULONGLONG now = GetTickCount64();
  for (auto& [mcv, chat] : Chats()) {
    const bool isIdle = chat.phase == Phase::kIdle;
    if (isIdle) {
      continue;
    }
    void* frame = edge::CopilotChatFrame();
    const bool isPanelReady = frame != nullptr;
    const bool isStopping = chat.phase == Phase::kStopping;
    if (isStopping) {
      const bool hasStoppedLooking = now - chat.phaseStartedAt > kStopWindowMs;
      if (hasStoppedLooking) {
        chat.phase = Phase::kIdle;
      } else if (isPanelReady) {
        StepStopping(mcv, chat, frame, now);
      }
      continue;
    }
    const bool isHiddenPageLate = chat.phase == Phase::kWaitingForPanel &&
                                  chat.isHeadless && !chat.isSent &&
                                  now - chat.phaseStartedAt > kFrontLoadWaitMs;
    if (isHiddenPageLate) {
      Log("[chat] the hidden chat page is not ready; asking through the panel");
      SendThroughPanel(chat);
      chat.phaseStartedAt = now;
      continue;
    }
    if (!isPanelReady) {
      const bool hasWaitedTooLong = now - chat.phaseStartedAt > kPanelWaitMs;
      if (hasWaitedTooLong) {
        Fail(chat, chat_target::Name() +
                       " isn't ready: its side panel did not open.");
      }
      continue;
    }
    const bool isWaitingForPanel = chat.phase == Phase::kWaitingForPanel;
    if (isWaitingForPanel) {
      StepWaitingForPanel(mcv, chat, frame, now);
    } else {
      StepWaitingForReply(mcv, chat, frame, now);
    }
  }
}

inline void RemoveAll() {
  Chats().clear();
}

}  // namespace edgeplus::assistant_chat
