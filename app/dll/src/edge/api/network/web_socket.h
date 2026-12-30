// web_socket.h — one WebSocket through msedge.dll's own network code, for a
// profile: no page, and the profile's cookies for the site go out as they would
// for a page of it. Edge's network service does the handshake and the framing;
// the two mojo client interfaces it answers on are implemented here. UI thread
// only.
#pragma once
#include <array>
#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include "edge/api/binding.h"
#include "edge/api/memory.h"
#include "edge/api/network/mojo_objects.h"
#include "edge/api/network/socket_messages.h"
#include "edge/api/network/web_socket_request.h"
#include "edge/api/strings.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

// Every call is on the UI thread, never after the WebSocket is gone, and none
// may end it. OnClose or OnFailure is the last, and exactly one of them comes.
class WebSocketListener {
 public:
  WebSocketListener(const WebSocketListener&) = delete;
  WebSocketListener& operator=(const WebSocketListener&) = delete;
  WebSocketListener(WebSocketListener&&) = delete;
  WebSocketListener& operator=(WebSocketListener&&) = delete;

  virtual void OnOpen() = 0;
  // Whole messages.
  virtual void OnText(std::string_view text) = 0;
  virtual void OnBinary(std::string_view bytes) = 0;
  // An open connection ended: the server's close code, 1005 when it gave none,
  // 1006 when the connection was lost.
  virtual void OnClose(int code) = 0;
  // It never opened. `httpStatus` is what the server answered the handshake
  // with, 0 when it did not.
  virtual void OnFailure(int netError, int httpStatus) = 0;

 protected:
  WebSocketListener() = default;
  ~WebSocketListener() = default;
};

// network::mojom::WebSocketHandshakeClient, its virtual functions in its order.
// What Edge passes by value arrives by address, for the callee to destroy.
class HandshakeClientInterface {
 public:
  HandshakeClientInterface() = default;
  virtual ~HandshakeClientInterface() = default;
  HandshakeClientInterface(const HandshakeClientInterface&) = delete;
  HandshakeClientInterface& operator=(const HandshakeClientInterface&) = delete;
  HandshakeClientInterface(HandshakeClientInterface&&) = delete;
  HandshakeClientInterface& operator=(HandshakeClientInterface&&) = delete;

  virtual void OnOpeningHandshakeStarted(void** handshakeRequest) = 0;
  virtual void OnFailure(const void* message, int32_t netError,
                         int32_t responseCode) = 0;
  virtual void OnConnectionEstablished(PendingMojoPipe* socket,
                                       PendingMojoPipe* clientReceiver,
                                       void** handshakeResponse,
                                       MojoHandle* readable,
                                       MojoHandle* writable) = 0;
};

// network::mojom::WebSocketClient, the same way.
class SocketClientInterface {
 public:
  SocketClientInterface() = default;
  virtual ~SocketClientInterface() = default;
  SocketClientInterface(const SocketClientInterface&) = delete;
  SocketClientInterface& operator=(const SocketClientInterface&) = delete;
  SocketClientInterface(SocketClientInterface&&) = delete;
  SocketClientInterface& operator=(SocketClientInterface&&) = delete;

  virtual void OnDataFrame(bool isLastOfMessage, SocketFrameKind kind,
                           uint64_t size) = 0;
  virtual void OnDropChannel(bool wasClean, uint16_t code,
                             const void* reason) = 0;
  virtual void OnClosingHandshake() = 0;
};

// What a WebSocket holds, at an address that stays: Edge has pointers to it.
class WebSocketConnection final : public HandshakeClientInterface,
                                  public SocketClientInterface {
 public:
  explicit WebSocketConnection(WebSocketListener& listener)
      : listener_(listener) {
  }
  ~WebSocketConnection() override {
    if (state_ == State::kOpen) {
      constexpr uint16_t kNormalClosure = 1000;
      StartClosing(kNormalClosure);
    }
    // The pipes' watchers first, as Edge's own clients go.
    readable_.reset();
    writable_.reset();
    using ResetFn = void(__fastcall*)(void*);
    Callable<ResetFn>(edge155::rva::MojoRemote_reset)(remote_);
  }
  WebSocketConnection(const WebSocketConnection&) = delete;
  WebSocketConnection& operator=(const WebSocketConnection&) = delete;
  WebSocketConnection(WebSocketConnection&&) = delete;
  WebSocketConnection& operator=(WebSocketConnection&&) = delete;

  void Connect(const WebSocketRequest& request) {
    const bool isSent = SendWebSocketRequest(request, handshakeReceiver_);
    if (!isSent) {
      Fail(kErrorFailed, 0);
      return;
    }
    handshakeReceiver_.OnDisconnect([this] {
      if (state_ == State::kConnecting) {
        Fail(kErrorFailed, 0);
      }
    });
  }

  void SendText(std::string_view text) {
    if (state_ != State::kOpen) {
      return;
    }
    using SendFn = void(__fastcall*)(void*, SocketFrameKind, uint64_t);
    Callable<SendFn>(edge155::rva::WebSocketProxy_SendMessage)(
        Proxy(), SocketFrameKind::kText, text.size());
    unsent_.append(text);
    WriteUnsent();
  }

  void OnOpeningHandshakeStarted(void** handshakeRequest) override {
    using FreeFn = void(__fastcall*)(void*, void**);
    Callable<FreeFn>(edge155::rva::WebSocketHandshakeRequest_Free)(
        nullptr, handshakeRequest);
  }

  void OnFailure(const void* /*message*/, int32_t netError,
                 int32_t responseCode) override {
    if (state_ != State::kConnecting) {
      return;
    }
    // Edge says -1 when no answer came.
    const bool isAnswered = responseCode > 0;
    Fail(netError, isAnswered ? responseCode : 0);
  }

  void OnConnectionEstablished(PendingMojoPipe* socket,
                               PendingMojoPipe* clientReceiver,
                               void** handshakeResponse, MojoHandle* readable,
                               MojoHandle* writable) override {
    FreeResponse(std::exchange(*handshakeResponse, nullptr));
    using BindFn = void(__fastcall*)(void*, PendingMojoPipe*);
    Callable<BindFn>(edge155::rva::WebSocketRemote_Bind)(remote_, socket);
    Callable<BindFn>(edge155::rva::WebSocketClientReceiver_Bind)(
        clientReceiver_.Get(), clientReceiver);
    clientReceiver_.OnDisconnect([this] {
      ConnectionDropped(kLostConnection);
    });
    readable_ = std::make_unique<WatchedDataPipe>(
        std::exchange(*readable, 0), PipeSignal::kReadable, [this] {
          ReadArrived();
        });
    writable_ = std::make_unique<WatchedDataPipe>(
        std::exchange(*writable, 0), PipeSignal::kWritable, [this] {
          WriteUnsent();
        });
    state_ = State::kOpen;
    using StartFn = void(__fastcall*)(void*);
    Callable<StartFn>(edge155::rva::WebSocketProxy_StartReceiving)(Proxy());
    readable_->NotifyWhenReady();
    listener_.OnOpen();
  }

  void OnDataFrame(bool isLastOfMessage, SocketFrameKind kind,
                   uint64_t size) override {
    messages_.AddFrame(
        {.kind = kind, .isLastOfMessage = isLastOfMessage, .size = size});
    const bool isTooBig = messages_.UnfinishedSize() > kLargestMessage;
    if (isTooBig && state_ == State::kOpen) {
      StartClosing(kMessageTooBig);
      End(kMessageTooBig);
      return;
    }
    HandOutMessages();
  }

  void OnDropChannel(bool /*wasClean*/, uint16_t code,
                     const void* /*reason*/) override {
    ConnectionDropped(code);
  }

  // The server began to close; Edge answers it, and OnDropChannel follows.
  void OnClosingHandshake() override {
  }

 private:
  enum class State : uint8_t {
    kConnecting,
    kOpen,
    kEnded
  };

  // net::ERR_FAILED.
  static constexpr int kErrorFailed = -2;
  static constexpr uint16_t kLostConnection = 1006;
  static constexpr uint16_t kMessageTooBig = 1009;
  // Far above any message of a service asked here; a page would be given it all.
  static constexpr uint64_t kLargestMessage = uint64_t{16} * 1024 * 1024;

  static void FreeResponse(void* response) {
    if (!response) {
      return;
    }
    using DtorFn = void(__fastcall*)(void*);
    Callable<DtorFn>(edge155::rva::WebSocketHandshakeResponse_dtor)(response);
    EdgeDelete(response);
  }

  [[nodiscard]] void* Proxy() {
    return Field<void*>(remote_, edge155::off::MOJOREMOTE_proxy);
  }

  void StartClosing(uint16_t code) {
    // An empty std::string.
    const std::array<uint64_t, 3> noReason{};
    using CloseFn = void(__fastcall*)(void*, uint16_t, const void*);
    Callable<CloseFn>(edge155::rva::WebSocketProxy_StartClosingHandshake)(
        Proxy(), code, noReason.data());
  }

  // The bytes of a message come on a pipe of their own, so the last of them may
  // still be under way when the end is told: that waits for them.
  void ConnectionDropped(uint16_t code) {
    if (dropCode_ || state_ != State::kOpen) {
      return;
    }
    dropCode_ = code;
    ReadArrived();
  }

  void ReadArrived() {
    if (state_ != State::kOpen) {
      return;
    }
    const MojoResult result =
        readable_->ReadSome([this](std::string_view bytes) {
          messages_.AddBytes(bytes);
        });
    HandOutMessages();
    const bool canMoreCome =
        result == MojoResult::kOk || result == MojoResult::kShouldWait;
    const bool isAllRead = !canMoreCome || !messages_.IsAwaitingBytes();
    if (dropCode_ && isAllRead) {
      End(*dropCode_);
      return;
    }
    if (canMoreCome) {
      readable_->NotifyWhenReady();
    }
  }

  void HandOutMessages() {
    while (state_ == State::kOpen) {
      const std::optional<SocketMessage> message = messages_.Next();
      if (!message) {
        return;
      }
      if (message->isText) {
        listener_.OnText(message->bytes);
      } else {
        listener_.OnBinary(message->bytes);
      }
    }
  }

  void WriteUnsent() {
    const bool canWrite = state_ == State::kOpen && !unsent_.empty();
    if (!canWrite) {
      return;
    }
    const MojoResult result = writable_->WriteSome(unsent_);
    const bool canTakeMore =
        result == MojoResult::kOk || result == MojoResult::kShouldWait;
    if (canTakeMore && !unsent_.empty()) {
      writable_->NotifyWhenReady();
    }
  }

  void Fail(int netError, int httpStatus) {
    state_ = State::kEnded;
    listener_.OnFailure(netError, httpStatus);
  }

  void End(uint16_t code) {
    state_ = State::kEnded;
    listener_.OnClose(code);
  }

  WebSocketListener& listener_;
  State state_ = State::kConnecting;
  // The code of a connection that is over while its last bytes are not all here.
  std::optional<uint16_t> dropCode_;
  SocketMessages messages_;
  std::string unsent_;
  MojoReceiver handshakeReceiver_{
      edge155::rva::WebSocketHandshakeClientStub_vftable,
      static_cast<HandshakeClientInterface*>(this)};
  MojoReceiver clientReceiver_{edge155::rva::WebSocketClientStub_vftable,
                               static_cast<SocketClientInterface*>(this)};
  // A mojo::Remote<network::mojom::WebSocket>.
  alignas(8) uint8_t remote_[edge155::off::MojoRemote_size] = {};
  std::unique_ptr<WatchedDataPipe> readable_;
  std::unique_ptr<WatchedDataPipe> writable_;
};

// A connection, closed (with code 1000) when this ends; it then calls nobody any
// more. Never end it inside a call of its listener.
class WebSocket {
 public:
  // Begins the handshake. The listener may be told of a failure before this
  // returns, and must outlive the WebSocket.
  [[nodiscard]] static WebSocket Open(const WebSocketRequest& request,
                                      WebSocketListener& listener) {
    WebSocket socket(std::make_unique<WebSocketConnection>(listener));
    socket.connection_->Connect(request);
    return socket;
  }

  // Sends one text message (UTF-8). Dropped unless the connection is open.
  void SendText(std::string_view text) {
    connection_->SendText(text);
  }

 private:
  explicit WebSocket(std::unique_ptr<WebSocketConnection> connection)
      : connection_(std::move(connection)) {
  }

  std::unique_ptr<WebSocketConnection> connection_;
};

}  // namespace edgeplus::edge
