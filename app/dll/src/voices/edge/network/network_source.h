// network_source.h — pure: what exchanges.h needs of Edge: a load, a socket or
// the one cookie, asked for with the sign-in of a profile and told of by its id.
// Edge's side of it is edge_network.h; the test has a stand-in.
#pragma once
#include <concepts>
#include <optional>
#include <string>
#include <string_view>
#include <variant>
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/network/secret_text.h"

namespace edgeplus::voices::network {

struct HttpLoad {
  HttpMethod method = HttpMethod::kGet;
  Cookies cookies = Cookies::kOfProfile;
  std::string address;
  // "Name: value\r\n" lines, which may have the token of an account in them.
  SecretText headers;
  // The same.
  SecretText body;
};

struct Socket {
  std::string address;
};

struct LastOrganization {};

// What Rust asked for, for as long as it is not begun. Edge adds the user's
// session to what leaves, and Edge+ never sees it.
struct WantedExchange {
  ExchangeId id{};
  Site site = Site::kNone;
  ProfileId profile{};
  std::variant<HttpLoad, Socket, LastOrganization> what;
};

// Hears what becomes of an exchange, on the UI thread.
class EventSink {
 public:
  virtual void Take(const NetworkEvent& event) = 0;

 protected:
  EventSink() = default;
  ~EventSink() = default;
  EventSink(const EventSink&) = default;
  EventSink& operator=(const EventSink&) = default;
  EventSink(EventSink&&) = default;
  EventSink& operator=(EventSink&&) = default;
};

template <class Candidate>
concept NetworkSource =
    requires(Candidate& network, const WantedExchange& wanted, ExchangeId id,
             std::string_view text, EventSink& sink) {
      // Why it could not be begun: the sink hears nothing of it then. Else it
      // may hear of it before this returns.
      {
        network.Begin(wanted, sink)
      } -> std::same_as<std::optional<NetworkFailure>>;
      // Only through a socket that is open. False when it can take none any more.
      { network.SendText(id, text) } -> std::same_as<bool>;
      // Takes the exchange back from Edge, and nothing is heard of it any more.
      // Never called from inside the sink: Edge's load or socket is still in the
      // call that brought the event. Nothing when there is no such exchange.
      { network.End(id) } -> std::same_as<void>;
    };

}  // namespace edgeplus::voices::network
