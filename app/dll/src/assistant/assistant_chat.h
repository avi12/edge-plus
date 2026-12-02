// assistant_chat.h — asking Copilot a question behind the scenes: it goes to the
// side panel's chat page while the panel stays closed (Edge front-loads the
// page when none is alive), then that page is read until the answer stops
// growing. Only when the page cannot take it (the first-use notice, no page)
// does it go through the panel, by the function the page's "Ask Copilot" menu
// runs. Edge has no API that returns the answer, so reading the chat page
// (chat_scripts.h) is ours.
#pragma once
#include <windows.h>
#include <functional>
#include <map>
#include <string>
#include <utility>
#include "assistant/ask_text.h"
#include "assistant/chat_scripts.h"
#include "assistant/chat_target.h"
#include "edge/api/window/browser.h"
#include "edge/api/window/copilot_panel.h"
#include "edge/api/page/scripts.h"
#include "edge/api/split/split_view.h"

namespace edgeplus::assistant_chat {

inline constexpr ULONGLONG kPanelWaitMs = 20000;
// How long a front-loaded chat page may take to appear before the question
// goes through the panel instead.
inline constexpr ULONGLONG kFrontLoadWaitMs = 15000;
inline constexpr ULONGLONG kReplyTimeoutMs = 120000;
inline constexpr ULONGLONG kStepMs = 700;
// After the panel was reloaded.
inline constexpr int kMaxResends = 2;
// How long a dialog may wait for the person before the question is given up.
inline constexpr ULONGLONG kUserWaitMs = 120000;
// How long a cancelled question keeps looking for the stop button, which shows
// only once the answer starts being written.
inline constexpr ULONGLONG kStopWindowMs = 8000;

inline constexpr char kPanelTitle[] = "Find the answer on this page";

enum class Notice {
  kNeedsUser,  // a dialog in the panel waits for the person
  kSent,       // the panel has the question; now waiting for the answer
};

enum class Phase {
  kIdle,
  kWaitingForPanel,
  kWaitingForReply,
  kStopping,  // cancelled after the question went in: stop the answer
};

using DoneFn = std::function<void(const ask_text::Reply&)>;
using NoticeFn = std::function<void(Notice)>;

struct Chat {
  void* browser = nullptr;
  HWND window = nullptr;
  Phase phase = Phase::kIdle;
  // Names the question; a late answer to an older one is dropped.
  unsigned long long token = 0;
  ULONGLONG phaseStartedAt = 0;
  ULONGLONG nextTryAt = 0;
  bool isScriptRunning = false;
  bool isNeedingUser = false;
  ULONGLONG blockedSince = 0;  // when a dialog first waited for the person
  int resendCount = 0;
  // The panel was closed when a question went in through it, so ReleasePanel
  // closes it again once the whole ask is over.
  bool isOurPanel = false;
  // The question goes straight to the chat page, hidden (Edge front-loads it
  // when it is not alive yet), and the panel never opens; `isSent` once it has.
  bool isHeadless = false;
  bool isSent = false;
  // How the last arm script was told the question goes in.
  chat_scripts::Delivery delivery = chat_scripts::Delivery::kAlreadyIn;
  std::string prompt;
  DoneFn onDone;
  NoticeFn onNotice;
};

inline std::string NameOf(const Chat& /*chat*/) {
  return chat_target::kCopilotTarget.name;
}

inline std::map<void*, Chat>& Chats() {
  static std::map<void*, Chat> chats;
  return chats;
}

// A closed window destroyed its views.
inline bool IsLive(void* mcv, const Chat& chat) {
  return (IsWindow(chat.window) != 0) && edge::McvForWindow(chat.window) == mcv;
}

inline void DropStale() {
  for (auto iEntry = Chats().begin(); iEntry != Chats().end();) {
    if (IsLive(iEntry->first, iEntry->second)) {
      ++iEntry;
    } else {
      iEntry = Chats().erase(iEntry);
    }
  }
}

inline Chat* ChatFor(void* mcv) {
  DropStale();
  const auto entry = Chats().find(mcv);
  return entry == Chats().end() ? nullptr : &entry->second;
}

inline Chat* Current(void* mcv, unsigned long long token) {
  Chat* chat = ChatFor(mcv);
  const bool isAsking =
      (chat != nullptr) && (chat->phase == Phase::kWaitingForPanel ||
                            chat->phase == Phase::kWaitingForReply);
  const bool isCurrent = isAsking && chat->token == token;
  return isCurrent ? chat : nullptr;
}

inline void Finish(Chat& chat, const ask_text::Reply& reply) {
  const DoneFn done = std::move(chat.onDone);
  chat.phase = Phase::kIdle;
  chat.onDone = nullptr;
  chat.onNotice = nullptr;
  chat.prompt.clear();
  if (done) {
    done(reply);
  }
}

inline void Fail(Chat& chat, const std::string& why) {
  Log("[chat] failed: %s", why.c_str());
  ask_text::Reply reply;
  reply.error = why;
  Finish(chat, reply);
}

// The way a person asks: the panel opens with the question in it. Only when the
// hidden page cannot take it (the first-use notice waits for the person, or
// Edge made no page).
inline void SendThroughPanel(Chat& chat) {
  if (!chat.isOurPanel) {
    chat.isOurPanel = !edge::IsCopilotPanelVisible(chat.browser);
  }
  chat.isHeadless = false;
  edge::SendPromptToSidePanel(chat.browser, chat.prompt, kPanelTitle);
}

inline void Dispatch(Chat& chat) {
  chat.isHeadless = true;
  chat.isSent = false;
  const bool hasChatPage = edge::CopilotChatFrame() != nullptr;
  if (!hasChatPage) {
    Log("[chat] no chat page yet: front-loading it hidden");
    edge::FrontLoadCopilotChat(chat.browser);
  }
  chat.phase = Phase::kWaitingForPanel;
  chat.phaseStartedAt = GetTickCount64();
  chat.nextTryAt = 0;
  chat.isScriptRunning = false;
}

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

inline void OnArmed(void* mcv, unsigned long long token,
                    const edge::ScriptResult& result) {
  Chat* chat = Current(mcv, token);
  if (!chat) {
    return;
  }
  chat->isScriptRunning = false;
  chat->nextTryAt = GetTickCount64() + kStepMs;
  const bool isHiddenUnsent = chat->isHeadless && !chat->isSent;
  const bool isNeedingUser =
      result.isString && result.text == chat_scripts::AnswerText(
                                            chat_scripts::ScriptAnswer::kUser);
  const bool isWaitingToSend = isNeedingUser && isHiddenUnsent;
  if (isWaitingToSend) {
    Log("[chat] the hidden chat shows its notice; asking through the panel");
    SendThroughPanel(*chat);
    return;
  }
  const bool isArmed =
      result.isString && result.text == chat_scripts::AnswerText(
                                            chat_scripts::ScriptAnswer::kArmed);
  if (!isArmed) {
    return;
  }
  const bool isTyped = chat->delivery == chat_scripts::Delivery::kTyped;
  const bool isUnsentTyped = isHiddenUnsent && isTyped;
  if (isUnsentTyped) {
    Log("[chat] typed the question into the hidden chat");
    chat->isSent = true;
  } else if (isHiddenUnsent) {
    void* chatFrame = edge::CopilotChatFrame();
    chat->isSent = (chatFrame != nullptr) &&
                   edge::AskChatFrame(chatFrame, chat->prompt, kPanelTitle);
    if (!chat->isSent) {
      Log("[chat] the hidden chat refused the question; opening the panel");
      SendThroughPanel(*chat);
    }
  }
  Log("[chat] chat armed (hidden: %d)", chat->isHeadless ? 1 : 0);
  chat->phase = Phase::kWaitingForReply;
  chat->phaseStartedAt = GetTickCount64();
  chat->nextTryAt = GetTickCount64() + kStepMs;
  if (chat->onNotice) {
    chat->onNotice(Notice::kSent);
  }
}

inline void OnReplyAnswer(void* mcv, unsigned long long token,
                          const edge::ScriptResult& result) {
  Chat* chat = Current(mcv, token);
  if (!chat) {
    return;
  }
  chat->isScriptRunning = false;
  const ULONGLONG now = GetTickCount64();
  chat->nextTryAt = now + kStepMs;
  const bool isNeedingUser =
      result.isString && result.text == chat_scripts::AnswerText(
                                            chat_scripts::ScriptAnswer::kUser);
  if (isNeedingUser) {
    // A dialog (a security check, a consent page) waits for the person in the
    // panel, which is open: do not count their time against the answer's.
    const bool isNewlyBlocked = chat->blockedSince == 0;
    if (isNewlyBlocked) {
      chat->blockedSince = now;
    }
    chat->phaseStartedAt = now;
    if (!chat->isNeedingUser) {
      chat->isNeedingUser = true;
      if (chat->onNotice) {
        chat->onNotice(Notice::kNeedsUser);
      }
    }
    const bool hasWaitedTooLong = now - chat->blockedSince > kUserWaitMs;
    if (hasWaitedTooLong) {
      Fail(*chat,
           NameOf(*chat) + " is still waiting for you to accept its notice.");
    }
    return;
  }
  chat->blockedSince = 0;
  const bool isReloaded =
      result.isString &&
      result.text ==
          chat_scripts::AnswerText(chat_scripts::ScriptAnswer::kReloaded);
  if (isReloaded) {
    const bool canSendAgain = chat->resendCount < kMaxResends;
    if (!canSendAgain) {
      Fail(*chat,
           NameOf(*chat) + "'s panel kept reloading before it answered.");
      return;
    }
    chat->resendCount++;
    Dispatch(*chat);
    return;
  }
  const bool isWaiting =
      !result.isString || result.text == chat_scripts::AnswerText(
                                             chat_scripts::ScriptAnswer::kWait);
  if (isWaiting) {
    return;
  }
  Finish(*chat, ask_text::ParseReply(result.text));
}

// Edge dispatches a question only to the iframeless panel's own page; the
// shell's chat iframe gets it typed into its composer.
inline chat_scripts::Delivery DeliveryFor(const Chat& chat, void* frame) {
  const bool isHiddenUnsent = chat.isHeadless && !chat.isSent;
  if (!isHiddenUnsent) {
    return chat_scripts::Delivery::kAlreadyIn;
  }
  return edge::IsChatPageFrame(frame) ? chat_scripts::Delivery::kByEdge
                                      : chat_scripts::Delivery::kTyped;
}

inline void StepWaitingForPanel(void* mcv, Chat& chat, void* frame,
                                ULONGLONG now) {
  const bool isDue = !chat.isScriptRunning && now >= chat.nextTryAt;
  if (!isDue) {
    return;
  }
  chat.isScriptRunning = true;
  chat.delivery = DeliveryFor(chat, frame);
  const unsigned long long token = chat.token;
  const bool isRunning = edge::RunScriptInFrame(
      frame,
      chat_scripts::ArmScript(chat_target::kCopilotTarget, chat.prompt,
                              chat.delivery),
      [mcv, token](const edge::ScriptResult& result) {
        OnArmed(mcv, token, result);
      });
  if (!isRunning) {
    chat.isScriptRunning = false;
    chat.nextTryAt = now + kStepMs;
  }
}

inline void StepWaitingForReply(void* mcv, Chat& chat, const void* frame,
                                ULONGLONG now) {
  const bool hasTimedOut = now - chat.phaseStartedAt > kReplyTimeoutMs;
  if (hasTimedOut) {
    Fail(chat, NameOf(chat) + " did not answer in time.");
    return;
  }
  const bool isDue = !chat.isScriptRunning && now >= chat.nextTryAt;
  if (!isDue) {
    return;
  }
  chat.isScriptRunning = true;
  const unsigned long long token = chat.token;
  const bool isRunning = edge::RunScriptInFrame(
      frame, chat_scripts::ReplyScript(chat_target::kCopilotTarget),
      [mcv, token](const edge::ScriptResult& result) {
        OnReplyAnswer(mcv, token, result);
      });
  if (!isRunning) {
    chat.isScriptRunning = false;
    chat.nextTryAt = now + kStepMs;
  }
}

inline void OnStopAnswer(void* mcv, unsigned long long token,
                         const edge::ScriptResult& result) {
  Chat* chat = ChatFor(mcv);
  const bool isStillStopping = (chat != nullptr) &&
                               chat->phase == Phase::kStopping &&
                               chat->token == token;
  if (!isStillStopping) {
    return;
  }
  chat->isScriptRunning = false;
  chat->nextTryAt = GetTickCount64() + kStepMs;
  const bool isStopped =
      result.isString &&
      result.text ==
          chat_scripts::AnswerText(chat_scripts::ScriptAnswer::kStopped);
  if (isStopped) {
    Log("[chat] answer stopped");
    chat->phase = Phase::kIdle;
  }
}

inline void StepStopping(void* mcv, Chat& chat, const void* frame,
                         ULONGLONG now) {
  const bool isDue = !chat.isScriptRunning && now >= chat.nextTryAt;
  if (!isDue) {
    return;
  }
  chat.isScriptRunning = true;
  const unsigned long long token = chat.token;
  const bool isRunning = edge::RunScriptInFrame(
      frame, chat_scripts::StopScript(chat_target::kCopilotTarget),
      [mcv, token](const edge::ScriptResult& result) {
        OnStopAnswer(mcv, token, result);
      });
  if (!isRunning) {
    chat.isScriptRunning = false;
    chat.nextTryAt = now + kStepMs;
  }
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
        Fail(chat, NameOf(chat) + " isn't ready: its side panel did not open.");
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
