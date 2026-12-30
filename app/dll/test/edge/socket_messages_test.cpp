// Unit tests for socket_messages.h.
#include <optional>
#include <string>
#include <string_view>
#include "check.h"
#include "edge/api/network/socket_messages.h"

namespace edgeplus {

using edge::SocketFrameKind;
using edge::SocketMessage;
using edge::SocketMessages;
using test::Check;

namespace {

constexpr bool kIsLast = true;
constexpr bool kIsNotLast = false;

void CheckNext(SocketMessages& messages, bool isText, const std::string& bytes,
               const char* what) {
  const std::optional<SocketMessage> message = messages.Next();
  Check(message.has_value(), what, "none");
  if (message) {
    Check(message->isText == isText, what, "of the other kind");
    Check(message->bytes == bytes, what, std::string(message->bytes));
  }
}

void CheckNone(SocketMessages& messages, const char* what) {
  Check(!messages.Next().has_value(), what);
}

void AddWhole(SocketMessages& messages, SocketFrameKind kind,
              const std::string& bytes) {
  messages.AddFrame({kind, kIsLast, bytes.size()});
}

void CheckStreamsOutOfStep() {
  SocketMessages messages;
  CheckNone(messages, "nothing came");
  AddWhole(messages, SocketFrameKind::kText, "hello");
  CheckNone(messages, "a frame without its bytes is no message");
  Check(messages.IsAwaitingBytes(), "its bytes are awaited");
  messages.AddBytes("hel");
  CheckNone(messages, "half of its bytes is no message");
  messages.AddBytes("loabc");
  CheckNext(messages, true, "hello", "the frame ahead of its bytes");
  Check(!messages.IsAwaitingBytes(), "bytes ahead of a frame await nothing");
  CheckNone(messages, "bytes without a frame are no message");
  AddWhole(messages, SocketFrameKind::kBinary, "abc");
  CheckNext(messages, false, "abc", "the bytes ahead of their frame");
  Check(messages.UnfinishedSize() == 0, "all was handed out");
}

void CheckSplitMessage() {
  const std::string first = "one";
  const std::string second = "two";
  const std::string third = "three";
  const std::string next = "four";
  SocketMessages messages;
  messages.AddBytes(first + second + third + next);
  messages.AddFrame({SocketFrameKind::kText, kIsNotLast, first.size()});
  messages.AddFrame(
      {SocketFrameKind::kContinuation, kIsNotLast, second.size()});
  CheckNone(messages, "a message without its last frame");
  const bool isAllHeld =
      messages.UnfinishedSize() == first.size() + second.size();
  Check(isAllHeld, "what a message that goes on holds");
  AddWhole(messages, SocketFrameKind::kContinuation, third);
  AddWhole(messages, SocketFrameKind::kBinary, next);
  CheckNext(messages, true, first + second + third,
            "a message of three frames");
  CheckNext(messages, false, next, "the one after it");
}

void CheckEmptyMessages() {
  SocketMessages messages;
  messages.AddFrame({SocketFrameKind::kText, kIsLast, 0});
  CheckNext(messages, true, "", "an empty message");
  messages.AddFrame({SocketFrameKind::kBinary, kIsNotLast, 2});
  messages.AddBytes("ab");
  messages.AddFrame({SocketFrameKind::kContinuation, kIsLast, 0});
  CheckNext(messages, false, "ab", "an empty last frame");
}

void CheckManyInOrder() {
  SocketMessages messages;
  constexpr int kMessageCount = 500;
  constexpr size_t kPieceSize = 7;
  std::string all;
  for (int i = 0; i < kMessageCount; i++) {
    const std::string bytes = "packet " + std::to_string(i);
    messages.AddFrame({SocketFrameKind::kBinary, kIsLast, bytes.size()});
    all += bytes;
  }
  int count = 0;
  for (size_t start = 0; start < all.size(); start += kPieceSize) {
    messages.AddBytes(std::string_view(all).substr(start, kPieceSize));
    while (const std::optional<SocketMessage> message = messages.Next()) {
      Check(message->bytes == "packet " + std::to_string(count),
            "every packet whole and in order", std::string(message->bytes));
      count++;
    }
  }
  Check(count == kMessageCount, "every packet came");
}

}  // namespace

[[nodiscard]] int RunChecks() {
  return test::RunAll({&CheckStreamsOutOfStep, &CheckSplitMessage,
                       &CheckEmptyMessages, &CheckManyInOrder});
}

}  // namespace edgeplus

int main() {
  return edgeplus::RunChecks();
}
