// chat_steps.h — a question's phases advanced one poll at a time: armed,
// waiting for the panel, waiting for the reply, stopping. UI thread only.
#pragma once
#include <windows.h>
#include "assistant/ask_reply.h"
#include "assistant/chat_scripts.h"
#include "assistant/chat_target.h"
#include "edge/api/window/copilot_panel.h"
#include "edge/api/page/scripts.h"
#include "assistant/chat_session.h"

namespace edgeplus::assistant_chat {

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

}  // namespace edgeplus::assistant_chat
