// exchanges.h — pure: what Rust asks of the services' sites, from the call on any
// thread to its last event, each of them told once. It knows nothing of what is
// asked. Edge's side of it is behind `Network` (network_source.h).
//
// The calls of Rust only change the list below, under its lock; Advance, on the
// UI thread, does the rest. So what is given up before its turn never leaves.
#pragma once
#include <algorithm>
#include <cstdint>
#include <functional>
#include <mutex>
#include <optional>
#include <string>
#include <utility>
#include <variant>
#include <vector>
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/network/network_source.h"

namespace edgeplus::voices::network {

// Whether nothing follows an event of this kind.
[[nodiscard]] constexpr bool IsLast(NetworkEventKind kind) {
  switch (kind) {
    case NetworkEventKind::kEnded:
    case NetworkEventKind::kClosed:
    case NetworkEventKind::kLastOrganization:
    case NetworkEventKind::kFailed:
      return true;
    case NetworkEventKind::kHead:
    case NetworkEventKind::kBody:
    case NetworkEventKind::kOpened:
    case NetworkEventKind::kText:
    case NetworkEventKind::kBinary:
      return false;
  }
  return false;
}

[[nodiscard]] constexpr NetworkEvent FailureOf(ExchangeId id,
                                               NetworkFailure failure) {
  return {.id = id,
          .kind = NetworkEventKind::kFailed,
          .status = static_cast<int32_t>(failure),
          .bytes = "",
          .length = 0};
}

template <NetworkSource Network>
class Exchanges final : private EventSink {
 public:
  // Called on the UI thread, without the lock.
  using Listener = std::function<void(const NetworkEvent&)>;
  // Asks for an Advance soon. Called on any thread, under the lock: it must
  // neither wait nor call back.
  using Wake = std::function<void()>;

  Exchanges(Network network, Listener listener, Wake wake)
      : network_(std::move(network)),
        listener_(std::move(listener)),
        wake_(std::move(wake)) {
  }
  // Close comes first: only the UI thread can take back what Edge has.
  ~Exchanges() = default;
  Exchanges(const Exchanges&) = delete;
  Exchanges& operator=(const Exchanges&) = delete;
  Exchanges(Exchanges&&) = delete;
  Exchanges& operator=(Exchanges&&) = delete;

  // Any thread. False unless its site is open: no event comes then.
  [[nodiscard]] bool Ask(WantedExchange wanted) {
    const std::scoped_lock lock(lock_);
    if (!IsOpenLocked(wanted.site)) {
      return false;
    }
    exchanges_.push_back({.wanted = std::move(wanted)});
    wake_();
    return true;
  }

  // Any thread. A text for a socket that isn't open yet waits for that. False
  // when there is no such socket, or none any more.
  [[nodiscard]] bool SendText(ExchangeId socket, std::string text) {
    const std::scoped_lock lock(lock_);
    const auto found = FindLocked(socket);
    const bool canTake = found != exchanges_.end() &&
                         found->state != State::kOver &&
                         std::holds_alternative<Socket>(found->wanted.what);
    if (!canTake) {
      return false;
    }
    found->unsentTexts.push_back(std::move(text));
    wake_();
    return true;
  }

  // Any thread. What hadn't left yet never does, and no event comes any more, but
  // for one that is being told right now. Edge ends the rest at the next Advance.
  void Cancel(ExchangeId id) {
    const std::scoped_lock lock(lock_);
    const auto found = FindLocked(id);
    if (found == exchanges_.end()) {
      return;
    }
    const bool hasBegun = found->state != State::kWaiting;
    if (!hasBegun) {
      exchanges_.erase(found);
      return;
    }
    found->state = State::kOver;
    found->unsentTexts.clear();
    wake_();
  }

  // On the UI thread: a voice that needs the site is in use.
  void OpenSite(Site site) {
    const std::scoped_lock lock(lock_);
    const bool isToBeOpened = !isClosed_ && !IsOpenLocked(site);
    if (isToBeOpened) {
      openSites_.push_back(site);
    }
  }

  // On the UI thread, from the message loop: ends what is over, begins what waits
  // and sends the texts of the sockets that are open.
  void Advance() {
    for (const ExchangeId over : TakeOutOver()) {
      network_.End(over);
    }
    while (const std::optional<WantedExchange> next = NextToBegin()) {
      const std::optional<NetworkFailure> failure =
          network_.Begin(*next, *this);
      if (failure) {
        Take(FailureOf(next->id, *failure));
      }
    }
    while (const std::optional<UnsentText> next = NextToSend()) {
      if (!network_.SendText(next->socket, next->text)) {
        Take(FailureOf(next->socket, NetworkFailure::kUnreachable));
      }
    }
  }

  // On the UI thread, at the switch-off of a site's voices: what is under way
  // with it ends, and whoever asks is refused until it is opened again. The other
  // sites go on.
  void RetireSite(Site site) {
    {
      const std::scoped_lock lock(lock_);
      std::erase(openSites_, site);
    }
    EndThose(
        [site](const WantedExchange& wanted) {
          return wanted.site == site;
        },
        NetworkFailure::kSwitchedOff);
  }

  // On the UI thread, before the profile goes.
  void EndProfile(ProfileId profile) {
    EndThose(
        [profile](const WantedExchange& wanted) {
          return wanted.profile == profile;
        },
        NetworkFailure::kNoProfile);
  }

  // On the UI thread: everything ends, and nothing is taken any more.
  void Close() {
    {
      const std::scoped_lock lock(lock_);
      isClosed_ = true;
      openSites_.clear();
    }
    EndThose(
        [](const WantedExchange&) {
          return true;
        },
        NetworkFailure::kSwitchedOff);
  }

  // Any thread, where Close can't be had: what Edge has is left to it, so this
  // must be too, and nobody hears of any of it from here on.
  void Abandon() {
    const std::scoped_lock lock(lock_);
    isClosed_ = true;
    openSites_.clear();
    for (Exchange& exchange : exchanges_) {
      exchange.state = State::kOver;
    }
  }

 private:
  enum class State : uint8_t {
    kWaiting,
    kUnderWay,
    // A socket that takes texts.
    kOpen,
    // Its last event was told, or nobody waits for it. Edge still has it: this may
    // have come from inside a call of its own.
    kOver
  };

  struct Exchange {
    WantedExchange wanted;
    State state = State::kWaiting;
    std::vector<std::string> unsentTexts;
  };

  struct UnsentText {
    ExchangeId socket{};
    std::string text;
  };

  void Take(const NetworkEvent& event) override {
    if (IsAwaited(event)) {
      listener_(event);
    }
  }

  // Whether somebody still waits for it, noting what it changes.
  [[nodiscard]] bool IsAwaited(const NetworkEvent& event) {
    const std::scoped_lock lock(lock_);
    const auto found = FindLocked(event.id);
    const bool isAwaited =
        found != exchanges_.end() && found->state != State::kOver;
    if (!isAwaited) {
      return false;
    }
    if (IsLast(event.kind)) {
      found->state = State::kOver;
      wake_();
      return true;
    }
    const bool isOpened = event.kind == NetworkEventKind::kOpened;
    if (isOpened) {
      found->state = State::kOpen;
      wake_();
    }
    return true;
  }

  // Ends those `isMeant` says yes to, and tells whoever waits for one of them.
  template <class IsMeant>
  void EndThose(IsMeant isMeant, NetworkFailure failure) {
    std::vector<ExchangeId> begun;
    std::vector<ExchangeId> awaited;
    {
      const std::scoped_lock lock(lock_);
      for (const Exchange& exchange : exchanges_) {
        if (!isMeant(exchange.wanted)) {
          continue;
        }
        const bool hasBegun = exchange.state != State::kWaiting;
        if (hasBegun) {
          begun.push_back(exchange.wanted.id);
        }
        const bool isAwaited = exchange.state != State::kOver;
        if (isAwaited) {
          awaited.push_back(exchange.wanted.id);
        }
      }
      std::erase_if(exchanges_, [&isMeant](const Exchange& exchange) {
        return isMeant(exchange.wanted);
      });
    }
    for (const ExchangeId id : begun) {
      network_.End(id);
    }
    for (const ExchangeId id : awaited) {
      listener_(FailureOf(id, failure));
    }
  }

  [[nodiscard]] std::vector<ExchangeId> TakeOutOver() {
    std::vector<ExchangeId> over;
    const std::scoped_lock lock(lock_);
    std::erase_if(exchanges_, [&over](const Exchange& exchange) {
      const bool isOver = exchange.state == State::kOver;
      if (isOver) {
        over.push_back(exchange.wanted.id);
      }
      return isOver;
    });
    return over;
  }

  // The oldest that waits, under way from here on. One at a time: the next may be
  // given up while Edge begins this one.
  [[nodiscard]] std::optional<WantedExchange> NextToBegin() {
    const std::scoped_lock lock(lock_);
    const auto found =
        std::ranges::find(exchanges_, State::kWaiting, &Exchange::state);
    if (found == exchanges_.end()) {
      return std::nullopt;
    }
    found->state = State::kUnderWay;
    // Takes the texts along; which kind it is, and whose, stays.
    return std::move(found->wanted);
  }

  // The oldest text of a socket that is open.
  [[nodiscard]] std::optional<UnsentText> NextToSend() {
    const std::scoped_lock lock(lock_);
    const auto found =
        std::ranges::find_if(exchanges_, [](const Exchange& exchange) {
          return exchange.state == State::kOpen &&
                 !exchange.unsentTexts.empty();
        });
    if (found == exchanges_.end()) {
      return std::nullopt;
    }
    UnsentText next{.socket = found->wanted.id,
                    .text = std::move(found->unsentTexts.front())};
    found->unsentTexts.erase(found->unsentTexts.begin());
    return next;
  }

  [[nodiscard]] bool IsOpenLocked(Site site) const {
    return std::ranges::find(openSites_, site) != openSites_.end();
  }

  [[nodiscard]] typename std::vector<Exchange>::iterator FindLocked(
      ExchangeId id) {
    return std::ranges::find_if(exchanges_, [id](const Exchange& exchange) {
      return exchange.wanted.id == id;
    });
  }

  // UI thread only.
  Network network_;
  Listener listener_;
  Wake wake_;
  // Guards the rest. Never held while Edge's code or the listener runs: either may
  // call back into here.
  std::mutex lock_;
  bool isClosed_ = false;
  std::vector<Site> openSites_;
  // From the call on until Edge has let go of it, in the order they came.
  std::vector<Exchange> exchanges_;
};

}  // namespace edgeplus::voices::network
