// chat_session.h — one question's state per window, how it ends, and how it is
// sent (the hidden chat page, else the side panel). UI thread only.
#pragma once
#include <windows.h>
#include <functional>
#include <map>
#include <string>
#include <utility>
#include "assistant/ask_reply.h"
#include "assistant/chat_scripts.h"
#include "assistant/chat_target.h"
#include "edge/api/window/browser.h"
#include "edge/api/window/copilot_panel.h"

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

}  // namespace edgeplus::assistant_chat
