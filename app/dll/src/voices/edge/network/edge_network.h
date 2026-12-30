// edge_network.h — Edge's side of exchanges.h: loads, sockets and the one cookie
// that Edge's own network code asks for with the sign-in of a regular profile.
// Nothing of it is in a tab, a window or a page. UI thread only.
//
// A load or a socket must not outlive its profile (profile_end.h).
#pragma once
#include <algorithm>
#include <array>
#include <cstdint>
#include <memory>
#include <optional>
#include <string_view>
#include <utility>
#include <variant>
#include <vector>
#include "core/log.h"
#include "core/safety/guard.h"
#include "edge/api/network/last_organization.h"
#include "edge/api/network/url_load.h"
#include "edge/api/network/web_socket.h"
#include "edge/resolve/availability.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/network/account_profile.h"
#include "voices/edge/network/network_source.h"

namespace edgeplus::voices::network {

// The features that ask through here: all are stood down when Edge's code faults
// as an exchange is begun or a text is sent. What Edge calls back with later is not
// guarded.
inline constexpr std::array kNetworkFeatures = {
    edge155::signatures::Feature::kClaudeVoices,
    edge155::signatures::Feature::kChatgptVoices};

[[nodiscard]] constexpr std::string_view MethodName(HttpMethod method) {
  switch (method) {
    case HttpMethod::kGet:
      return "GET";
    case HttpMethod::kPost:
      return "POST";
    case HttpMethod::kPatch:
      return "PATCH";
  }
  return "";
}

// What Edge has of one exchange, which is no more than this for a question. Its
// end takes that back.
class RunningExchange {
 public:
  RunningExchange(const WantedExchange& wanted, EventSink& sink)
      : id_(wanted.id), site_(wanted.site), sink_(&sink) {
  }
  virtual ~RunningExchange() = default;
  RunningExchange(const RunningExchange&) = delete;
  RunningExchange& operator=(const RunningExchange&) = delete;
  RunningExchange(RunningExchange&&) = delete;
  RunningExchange& operator=(RunningExchange&&) = delete;

  [[nodiscard]] ExchangeId Id() const {
    return id_;
  }

  // Nothing is told from here on: whoever listened may go before this does.
  void Silence() {
    sink_ = nullptr;
  }

  // Nothing where no text can be sent.
  virtual void SendText(std::string_view /*text*/) {
  }

  void Tell(NetworkEventKind kind, std::string_view bytes = {},
            int status = 0) const {
    if (!sink_) {
      return;
    }
    sink_->Take({.id = id_,
                 .kind = kind,
                 .status = status,
                 .bytes = bytes.data(),
                 .length = bytes.size()});
  }

 protected:
  // `netError` is one of Edge's own (net_error_list.h). An HTTP status only when
  // the site answered with one.
  void TellFailure(NetworkFailure failure, int netError,
                   int httpStatus = 0) const {
    const std::string_view origin = SiteOrigin(site_);
    Log("[network] %.*s: net error %d, HTTP status %d",
        static_cast<int>(origin.size()), origin.data(), netError, httpStatus);
    Tell(NetworkEventKind::kFailed, {}, static_cast<int>(failure));
  }

 private:
  ExchangeId id_;
  Site site_;
  EventSink* sink_;
};

class RunningLoad final : public RunningExchange,
                          private edge::UrlLoadListener {
 public:
  using RunningExchange::RunningExchange;

  void Start(const edge::UrlLoadRequest& request) {
    load_.Start(request, *this);
  }

 private:
  void OnHead(int status, std::string_view headerLines) override {
    Tell(NetworkEventKind::kHead, headerLines, status);
  }
  void OnBody(std::string_view bytes) override {
    Tell(NetworkEventKind::kBody, bytes);
  }
  void OnEnd(int netError) override {
    const bool isWhole = netError == 0;
    if (isWhole) {
      Tell(NetworkEventKind::kEnded);
      return;
    }
    TellFailure(NetworkFailure::kUnreachable, netError);
  }

  edge::UrlLoad load_;
};

class RunningSocket final : public RunningExchange,
                            private edge::WebSocketListener {
 public:
  using RunningExchange::RunningExchange;

  void Open(const edge::WebSocketRequest& request) {
    socket_ = edge::WebSocket::Open(request, *this);
  }
  void SendText(std::string_view text) override {
    if (socket_) {
      socket_->SendText(text);
    }
  }

 private:
  void OnOpen() override {
    Tell(NetworkEventKind::kOpened);
  }
  void OnText(std::string_view text) override {
    Tell(NetworkEventKind::kText, text);
  }
  void OnBinary(std::string_view bytes) override {
    Tell(NetworkEventKind::kBinary, bytes);
  }
  void OnClose(int code) override {
    Tell(NetworkEventKind::kClosed, {}, code);
  }
  void OnFailure(int netError, int httpStatus) override {
    const bool isRefused = httpStatus != 0;
    TellFailure(isRefused ? NetworkFailure::kHandshakeRefused
                          : NetworkFailure::kUnreachable,
                netError, httpStatus);
  }

  // None before Open.
  std::optional<edge::WebSocket> socket_;
};

class EdgeNetwork {
 public:
  // Only for a regular profile that a browser window shows, its own or an
  // InPrivate one's: the id may name one that is gone. A Guest window has none,
  // and nobody is asked for it.
  [[nodiscard]] std::optional<NetworkFailure> Begin(
      const WantedExchange& wanted, EventSink& sink) {
    std::optional<NetworkFailure> failure;
    const bool hasRun = RunGuarded([this, &wanted, &sink, &failure] {
      void* browserContext = ShownBrowserContext(wanted.profile);
      if (!browserContext) {
        Log("[network] no window shows the profile to ask a service with");
        failure = NetworkFailure::kNoProfile;
        return;
      }
      if (!edge::IsRegularProfile(browserContext)) {
        failure = NetworkFailure::kNoAccount;
        return;
      }
      std::visit(
          [&](const auto& what) {
            BeginInEdge(what, wanted, browserContext, sink);
          },
          wanted.what);
    });
    if (!hasRun) {
      return NetworkFailure::kUnreachable;
    }
    return failure;
  }

  [[nodiscard]] bool SendText(ExchangeId socket, std::string_view text) {
    const auto found = Find(socket);
    return found != running_.end() && RunGuarded([&found, text] {
             (*found)->SendText(text);
           });
  }

  void End(ExchangeId id) {
    const auto found = Find(id);
    if (found == running_.end()) {
      return;
    }
    // Forgotten first: ending it can call back into here. A fault as it was begun
    // left a reference, and then it lives on.
    std::shared_ptr<RunningExchange> ended = std::move(*found);
    running_.erase(found);
    ended->Silence();
    guard::Undo("an exchange with a service", [&ended] {
      ended.reset();
    });
  }

 private:
  // Shared only so that an answer can tell whether its question is over.
  using Running = std::vector<std::shared_ptr<RunningExchange>>;

  // Each of these has a reference of its own while Edge's code runs. A fault there
  // leaves that one behind, and what Edge may have been given stays whole.
  void BeginInEdge(const HttpLoad& wantedLoad, const WantedExchange& wanted,
                   void* browserContext, EventSink& sink) {
    const auto load = std::make_shared<RunningLoad>(wanted, sink);
    running_.push_back(load);
    load->Start({.browserContext = browserContext,
                 .address = wantedLoad.address,
                 .origin = SiteOrigin(wanted.site),
                 .hasCookies = wantedLoad.cookies == Cookies::kOfProfile,
                 .method = MethodName(wantedLoad.method),
                 .headers = wantedLoad.headers.View(),
                 .body = wantedLoad.body.View()});
  }

  void BeginInEdge(const Socket& wantedSocket, const WantedExchange& wanted,
                   void* browserContext, EventSink& sink) {
    const auto socket = std::make_shared<RunningSocket>(wanted, sink);
    running_.push_back(socket);
    socket->Open({.browserContext = browserContext,
                  .address = wantedSocket.address,
                  .origin = SiteOrigin(wanted.site)});
  }

  void BeginInEdge(const LastOrganization& /*what*/,
                   const WantedExchange& wanted, void* browserContext,
                   EventSink& sink) {
    const auto question = std::make_shared<RunningExchange>(wanted, sink);
    running_.push_back(question);
    // Edge can't be told to forget it, so an answer may come after the question is
    // over: that one is dropped.
    edge::AskLastOrganization(
        browserContext,
        [weakQuestion = std::weak_ptr(question)](std::string_view value) {
          if (const auto asked = weakQuestion.lock()) {
            asked->Tell(NetworkEventKind::kLastOrganization, value);
          }
        });
  }

  [[nodiscard]] Running::iterator Find(ExchangeId id) {
    return std::ranges::find_if(running_, [id](const auto& exchange) {
      return exchange->Id() == id;
    });
  }

  // Whether `step` ran to its end. After a fault, none of the features does any
  // more.
  template <class Step>
  static bool RunGuarded(Step step) {
    const bool hasRun =
        guard::Run(FeatureInUse(), "asking a service", std::move(step));
    if (!hasRun) {
      std::ranges::for_each(kNetworkFeatures, availability::StandDown);
    }
    return hasRun;
  }

  // The first of the features that is still on: guard::Run does nothing for one
  // that is off.
  [[nodiscard]] static edge155::signatures::Feature FeatureInUse() {
    const auto found =
        std::ranges::find_if(kNetworkFeatures, availability::IsAvailable);
    return found == kNetworkFeatures.end() ? kNetworkFeatures.front() : *found;
  }

  Running running_;
};

}  // namespace edgeplus::voices::network
