// socket_messages.h — the whole messages of a WebSocket, put together from the
// two streams Edge splits one into: what each frame is, and the bytes of all of
// them. Either may be ahead of the other. Pure logic.
#pragma once
#include <cstdint>
#include <deque>
#include <optional>
#include <string>
#include <string_view>
#include <utility>

namespace edgeplus::edge {

// network::mojom::WebSocketMessageType.
enum class SocketFrameKind : int32_t {
  kContinuation = 0,
  kText = 1,
  kBinary = 2
};

struct SocketFrame {
  SocketFrameKind kind = SocketFrameKind::kContinuation;
  bool isLastOfMessage = false;
  uint64_t size = 0;
};

struct SocketMessage {
  bool isText = false;
  // Good until the next call.
  std::string_view bytes;
};

class SocketMessages {
 public:
  void AddFrame(const SocketFrame& frame) {
    announcedSize_ += frame.size;
    frames_.push_back(frame);
  }

  void AddBytes(std::string_view bytes) {
    received_.erase(0, std::exchange(messageStart_, 0));
    received_.append(bytes);
  }

  // The next whole message, or none until more has come.
  [[nodiscard]] std::optional<SocketMessage> Next() {
    while (!frames_.empty()) {
      const SocketFrame frame = frames_.front();
      const size_t unjoinedSize =
          received_.size() - messageStart_ - messageSize_;
      const bool hasItsBytes = frame.size <= unjoinedSize;
      if (!hasItsBytes) {
        return std::nullopt;
      }
      frames_.pop_front();
      messageSize_ += static_cast<size_t>(frame.size);
      const bool isContinuation = frame.kind == SocketFrameKind::kContinuation;
      if (!isContinuation) {
        isText_ = frame.kind == SocketFrameKind::kText;
      }
      if (frame.isLastOfMessage) {
        return TakeMessage();
      }
    }
    return std::nullopt;
  }

  // Whether a frame was announced whose bytes have not all come.
  [[nodiscard]] bool IsAwaitingBytes() const {
    return !frames_.empty();
  }

  // How much of messages that are not whole yet there is to hold.
  [[nodiscard]] uint64_t UnfinishedSize() const {
    return announcedSize_;
  }

 private:
  SocketMessage TakeMessage() {
    const size_t size = std::exchange(messageSize_, 0);
    const size_t start = std::exchange(messageStart_, messageStart_ + size);
    announcedSize_ -= size;
    return {isText_, std::string_view(received_).substr(start, size)};
  }

  std::deque<SocketFrame> frames_;
  std::string received_;
  // The message being put together, in `received_`: what is before it was handed
  // out.
  size_t messageStart_ = 0;
  size_t messageSize_ = 0;
  uint64_t announcedSize_ = 0;
  bool isText_ = false;
};

}  // namespace edgeplus::edge
