// exchanges_test.cpp — unit tests for what Rust asks of the services' sites
// (claude.ai, chatgpt.com, gemini.google.com), with a stand-in for Edge.
#include "voices/edge/network/exchanges.h"

#include <algorithm>
#include <array>
#include <atomic>
#include <cstddef>
#include <cstdint>
#include <functional>
#include <map>
#include <optional>
#include <string>
#include <string_view>
#include <thread>
#include <utility>
#include <variant>
#include <vector>

#include "check.h"

namespace {

using edgeplus::test::Check;
using edgeplus::test::RunAll;
using edgeplus::voices::ExchangeId;
using edgeplus::voices::NetworkEvent;
using edgeplus::voices::NetworkEventKind;
using edgeplus::voices::NetworkFailure;
using edgeplus::voices::ProfileId;
using edgeplus::voices::Site;
using edgeplus::voices::network::EventSink;
using edgeplus::voices::network::Exchanges;
using edgeplus::voices::network::HttpLoad;
using edgeplus::voices::network::LastOrganization;
using edgeplus::voices::network::SecretText;
using edgeplus::voices::network::Socket;
using edgeplus::voices::network::WantedExchange;

constexpr ProfileId kReader{1};
constexpr ProfileId kOther{2};
constexpr ExchangeId kFirst{1};
constexpr ExchangeId kSecond{2};
constexpr ExchangeId kThird{3};

struct SentText {
  ExchangeId socket{};
  std::string text;
};

// What an exchange was begun with, empty for one that is no load.
struct Begun {
  std::string address;
  std::string headers;
  std::string body;
};

struct FakeEdge {
  std::vector<Begun> begun;
  // Under way in Edge, with who hears of each.
  std::map<ExchangeId, EventSink*> running;
  std::vector<SentText> sent;
  std::optional<NetworkFailure> failure;
  bool canSend = true;
  bool isInEvent = false;
  // What else happens while Edge begins one.
  std::function<void(ExchangeId id)> whileBeginning;

  void Tell(ExchangeId id, NetworkEventKind kind, std::string_view bytes = "",
            int status = 0) {
    const auto found = running.find(id);
    Check(found != running.end(), "Edge has it still");
    isInEvent = true;
    found->second->Take({.id = id,
                         .kind = kind,
                         .status = status,
                         .bytes = bytes.data(),
                         .length = bytes.size()});
    isInEvent = false;
  }
};

class FakeNetwork {
 public:
  explicit FakeNetwork(FakeEdge& edge) : edge_(&edge) {
  }
  [[nodiscard]] std::optional<NetworkFailure> Begin(
      const WantedExchange& wanted, EventSink& sink) {
    if (edge_->failure) {
      return edge_->failure;
    }
    const auto* load = std::get_if<HttpLoad>(&wanted.what);
    edge_->begun.push_back(
        load ? Begun{.address = load->address,
                     .headers = std::string(load->headers.View()),
                     .body = std::string(load->body.View())}
             : Begun{});
    edge_->running[wanted.id] = &sink;
    if (edge_->whileBeginning) {
      edge_->whileBeginning(wanted.id);
    }
    return std::nullopt;
  }
  [[nodiscard]] bool SendText(ExchangeId socket, std::string_view text) {
    if (edge_->canSend) {
      edge_->sent.push_back({.socket = socket, .text = std::string(text)});
    }
    return edge_->canSend;
  }
  void End(ExchangeId id) {
    Check(!edge_->isInEvent, "none is ended inside its own event");
    edge_->running.erase(id);
  }

 private:
  FakeEdge* edge_;
};

struct ToldEvent {
  ExchangeId id{};
  NetworkEventKind kind = NetworkEventKind::kFailed;
  int32_t status = 0;
  std::string bytes;
};

// The exchanges with their stand-ins, driven as the bridge drives them.
struct Stage {
  FakeEdge edge;
  std::vector<ToldEvent> told;
  std::atomic<int> wakes = 0;
  Exchanges<FakeNetwork> exchanges{
      FakeNetwork(edge),
      [this](const NetworkEvent& event) {
        told.push_back({.id = event.id,
                        .kind = event.kind,
                        .status = event.status,
                        .bytes = {event.bytes, event.length}});
      },
      [this] {
        wakes++;
      }};

  Stage() {
    exchanges.OpenSite(Site::kClaude);
    exchanges.OpenSite(Site::kChatgpt);
  }

  [[nodiscard]] bool AskLoad(ExchangeId id, Site site = Site::kClaude,
                             ProfileId profile = kReader) {
    return exchanges.Ask({.id = id,
                          .site = site,
                          .profile = profile,
                          .what = HttpLoad{.address = "address",
                                           .headers = SecretText("headers"),
                                           .body = SecretText("body")}});
  }
  [[nodiscard]] bool AskSocket(ExchangeId id) {
    return exchanges.Ask({.id = id,
                          .site = Site::kClaude,
                          .profile = kReader,
                          .what = Socket{.address = "address"}});
  }
  // As the message loop does, once somebody asked for it.
  void AdvanceIfWoken() {
    if (wakes.exchange(0) > 0) {
      exchanges.Advance();
    }
  }
  void BeginLoad(ExchangeId id, Site site = Site::kClaude,
                 ProfileId profile = kReader) {
    Check(AskLoad(id, site, profile), "the load is taken");
    AdvanceIfWoken();
  }
  void CheckOnlyEvent(ExchangeId id, NetworkEventKind kind, int32_t status,
                      const char* what) {
    const bool isAsExpected = told.size() == 1 && told.front().id == id &&
                              told.front().kind == kind &&
                              told.front().status == status;
    Check(isAsExpected, what, std::to_string(told.size()));
    told.clear();
  }
  void CheckOnlyFailure(ExchangeId id, NetworkFailure failure,
                        const char* what) {
    CheckOnlyEvent(id, NetworkEventKind::kFailed, static_cast<int32_t>(failure),
                   what);
  }
};

void TestALoadFromStartToEnd() {
  constexpr int kStatusOk = 200;
  Stage stage;
  Check(stage.AskLoad(kFirst), "taken");
  Check(stage.edge.begun.empty(), "nothing is begun on the asking thread");
  stage.AdvanceIfWoken();
  Check(stage.edge.begun.size() == 1, "begun once");
  const Begun& load = stage.edge.begun.front();
  Check(load.address == "address" && load.headers == "headers" &&
            load.body == "body",
        "with all that was asked");
  stage.edge.Tell(kFirst, NetworkEventKind::kHead, "a: b\n", kStatusOk);
  Check(stage.told.front().bytes == "a: b\n", "the header lines");
  stage.CheckOnlyEvent(kFirst, NetworkEventKind::kHead, kStatusOk, "the head");
  stage.edge.Tell(kFirst, NetworkEventKind::kBody, "one");
  stage.edge.Tell(kFirst, NetworkEventKind::kBody, "two");
  Check(stage.told.size() == 2 && stage.told.back().bytes == "two",
        "the body as it arrives");
  stage.told.clear();
  stage.edge.Tell(kFirst, NetworkEventKind::kEnded);
  stage.CheckOnlyEvent(kFirst, NetworkEventKind::kEnded, 0, "the end");
  Check(stage.edge.running.size() == 1, "Edge's load outlives its own call");
  stage.AdvanceIfWoken();
  Check(stage.edge.running.empty(), "and goes right after it");
}

void TestASiteThatIsNotOpen() {
  Stage stage;
  Check(!stage.AskLoad(kFirst, Site::kGemini), "refused");
  Check(!stage.exchanges.Ask({.id = kSecond, .site = Site::kNone, .what = {}}),
        "no site is not one");
  stage.exchanges.Advance();
  const bool isNothingDone = stage.edge.begun.empty() && stage.told.empty();
  Check(isNothingDone, "and nothing is told");
}

void TestWhatIsGivenUpBeforeItsTurnNeverLeaves() {
  Stage stage;
  Check(stage.AskLoad(kFirst), "taken");
  stage.exchanges.Cancel(kFirst);
  stage.exchanges.Advance();
  Check(stage.edge.begun.empty(), "it never left");
  // The second is given up while Edge begins the first.
  stage.edge.whileBeginning = [&stage](ExchangeId id) {
    const bool isFirst = id == kFirst;
    if (isFirst) {
      stage.exchanges.Cancel(kSecond);
    }
  };
  Check(stage.AskLoad(kFirst) && stage.AskLoad(kSecond), "both are taken");
  stage.exchanges.Advance();
  Check(stage.edge.begun.size() == 1, "nor did that one");
  Check(stage.told.empty(), "and nobody is told");
}

void TestCancelUnderWay() {
  Stage stage;
  stage.BeginLoad(kFirst);
  stage.exchanges.Cancel(kFirst);
  stage.edge.Tell(kFirst, NetworkEventKind::kBody, "late");
  stage.edge.Tell(kFirst, NetworkEventKind::kEnded);
  Check(stage.told.empty(), "nothing is told from there on");
  stage.AdvanceIfWoken();
  Check(stage.edge.running.empty(), "and Edge ends it");
  stage.exchanges.Cancel(kFirst);
  Check(stage.wakes == 0, "a second time does nothing");
}

void TestALoadThatEndsAsItBegins() {
  Stage stage;
  stage.edge.whileBeginning = [&stage](ExchangeId id) {
    stage.edge.Tell(id, NetworkEventKind::kEnded);
  };
  stage.BeginLoad(kFirst);
  stage.CheckOnlyEvent(kFirst, NetworkEventKind::kEnded, 0, "told");
  stage.AdvanceIfWoken();
  Check(stage.edge.running.empty(), "and gone");
}

void TestAProfileWithoutAWindow() {
  Stage stage;
  stage.edge.failure = NetworkFailure::kNoProfile;
  stage.BeginLoad(kFirst);
  stage.CheckOnlyFailure(kFirst, NetworkFailure::kNoProfile, "told why");
  stage.AdvanceIfWoken();
  Check(stage.told.empty() && stage.wakes == 0, "once");
}

void TestTextsWaitForTheirSocket() {
  Stage stage;
  Check(stage.AskSocket(kFirst), "the socket is taken");
  Check(stage.exchanges.SendText(kFirst, "one"), "a text right behind it too");
  stage.AdvanceIfWoken();
  Check(stage.exchanges.SendText(kFirst, "two"), "and one as it connects");
  stage.AdvanceIfWoken();
  Check(stage.edge.sent.empty(), "none is sent yet");
  stage.edge.Tell(kFirst, NetworkEventKind::kOpened);
  Check(stage.edge.sent.empty(), "nor from inside Edge's call");
  stage.CheckOnlyEvent(kFirst, NetworkEventKind::kOpened, 0, "it is open");
  stage.AdvanceIfWoken();
  const bool isInOrder = stage.edge.sent.size() == 2 &&
                         stage.edge.sent.front().text == "one" &&
                         stage.edge.sent.back().text == "two";
  Check(isInOrder, "then both, in order");
  stage.edge.Tell(kFirst, NetworkEventKind::kText, "answer");
  Check(stage.told.front().bytes == "answer", "what comes back is told");
  stage.told.clear();
  stage.edge.Tell(kFirst, NetworkEventKind::kClosed, "", 1);
  stage.CheckOnlyEvent(kFirst, NetworkEventKind::kClosed, 1, "and its end");
  Check(!stage.exchanges.SendText(kFirst, "three"), "no more text then");
}

void TestTextsForNoSocket() {
  Stage stage;
  Check(!stage.exchanges.SendText(kFirst, "one"), "there is none");
  stage.BeginLoad(kFirst);
  Check(!stage.exchanges.SendText(kFirst, "one"), "a load takes none");
}

void TestATextGivenUpNeverLeaves() {
  Stage stage;
  Check(stage.AskSocket(kFirst), "taken");
  stage.AdvanceIfWoken();
  stage.edge.Tell(kFirst, NetworkEventKind::kOpened);
  stage.AdvanceIfWoken();
  Check(stage.exchanges.SendText(kFirst, "one"), "its text too");
  stage.exchanges.Cancel(kFirst);
  stage.AdvanceIfWoken();
  Check(stage.edge.sent.empty(), "it stays here");
  Check(stage.edge.running.empty(), "and the socket goes");
}

void TestASocketThatTakesNoTextAnyMore() {
  Stage stage;
  Check(stage.AskSocket(kFirst), "taken");
  stage.AdvanceIfWoken();
  stage.edge.Tell(kFirst, NetworkEventKind::kOpened);
  stage.told.clear();
  stage.edge.canSend = false;
  Check(stage.exchanges.SendText(kFirst, "one") &&
            stage.exchanges.SendText(kFirst, "two"),
        "both are taken");
  stage.AdvanceIfWoken();
  stage.CheckOnlyFailure(kFirst, NetworkFailure::kUnreachable, "told once");
}

void TestOneSiteGoesAndTheOtherStays() {
  Stage stage;
  stage.BeginLoad(kFirst);
  stage.BeginLoad(kSecond, Site::kChatgpt);
  Check(stage.AskLoad(kThird, Site::kChatgpt), "one more waits");
  stage.exchanges.RetireSite(Site::kChatgpt);
  Check(stage.told.size() == 2, "both of the site end");
  Check(std::ranges::all_of(stage.told,
                            [](const ToldEvent& event) {
                              return event.kind == NetworkEventKind::kFailed &&
                                     event.status ==
                                         static_cast<int32_t>(
                                             NetworkFailure::kSwitchedOff);
                            }),
        "as switched off");
  Check(stage.edge.running.size() == 1 && stage.edge.running.contains(kFirst),
        "the other site's load goes on");
  stage.AdvanceIfWoken();
  Check(stage.edge.begun.size() == 2, "what waited never leaves");
  Check(!stage.AskLoad(kThird, Site::kChatgpt), "it is refused from there on");
  stage.exchanges.OpenSite(Site::kChatgpt);
  Check(stage.AskLoad(kThird, Site::kChatgpt), "until it is opened again");
}

void TestAProfileThatEnds() {
  Stage stage;
  stage.BeginLoad(kFirst);
  stage.BeginLoad(kSecond, Site::kChatgpt, kOther);
  stage.exchanges.EndProfile(kReader);
  Check(stage.edge.running.size() == 1 && stage.edge.running.contains(kSecond),
        "its load is gone at once, the other profile's not");
  stage.CheckOnlyFailure(kFirst, NetworkFailure::kNoProfile, "and it is told");
  stage.exchanges.EndProfile(kReader);
  Check(stage.told.empty(), "a second time does nothing");
}

void TestWhatIsOverIsNotToldAgain() {
  Stage stage;
  stage.BeginLoad(kFirst);
  stage.edge.Tell(kFirst, NetworkEventKind::kEnded);
  stage.told.clear();
  // Before the next Advance, which would have taken it back.
  stage.exchanges.EndProfile(kReader);
  Check(stage.edge.running.empty(), "Edge's load does not outlive its profile");
  Check(stage.told.empty(), "but its end was told");
}

void TestClose() {
  Stage stage;
  stage.BeginLoad(kFirst);
  stage.exchanges.Close();
  Check(stage.edge.running.empty(), "nothing is left with Edge");
  stage.CheckOnlyFailure(kFirst, NetworkFailure::kSwitchedOff, "it is told");
  stage.exchanges.OpenSite(Site::kClaude);
  Check(!stage.AskLoad(kSecond), "nothing is taken any more");
  Check(stage.wakes == 0, "and nothing wakes");
}

void TestWhatIsAbandonedIsSilent() {
  Stage stage;
  stage.BeginLoad(kFirst);
  stage.exchanges.Abandon();
  stage.edge.Tell(kFirst, NetworkEventKind::kEnded);
  Check(stage.told.empty() && stage.wakes == 0, "nobody hears of it");
  Check(!stage.AskLoad(kSecond), "nor is anything taken");
}

void TestTheLastOrganization() {
  Stage stage;
  Check(stage.exchanges.Ask({.id = kFirst,
                             .site = Site::kClaude,
                             .profile = kReader,
                             .what = LastOrganization{}}),
        "taken");
  stage.AdvanceIfWoken();
  stage.edge.Tell(kFirst, NetworkEventKind::kLastOrganization, "value");
  Check(stage.told.front().bytes == "value", "its value");
  stage.CheckOnlyEvent(kFirst, NetworkEventKind::kLastOrganization, 0, "once");
  stage.AdvanceIfWoken();
  Check(stage.edge.running.empty(), "and it is over");
}

constexpr uint64_t kAsksEach = 2'000;

[[nodiscard]] bool IsGivenUp(uint64_t number) {
  return number % 2 != 0;
}

// Asks from `firstNumber` on, and gives up every other one right away.
void AskFrom(Stage& stage, uint64_t firstNumber, std::atomic<int>& refused) {
  for (uint64_t i = firstNumber; i < firstNumber + kAsksEach; i++) {
    if (!stage.AskLoad(ExchangeId{i})) {
      refused++;
    }
    if (IsGivenUp(i)) {
      stage.exchanges.Cancel(ExchangeId{i});
    }
  }
}

// They ask while the main thread carries it out.
void TestManyThreads() {
  constexpr uint64_t kThreadCount = 4;
  Stage stage;
  stage.edge.whileBeginning = [&stage](ExchangeId id) {
    stage.edge.Tell(id, NetworkEventKind::kEnded);
  };
  std::atomic<uint64_t> threadsLeft = kThreadCount;
  std::atomic<int> refused = 0;
  std::array<std::jthread, kThreadCount> threads;
  for (uint64_t i = 0; i < kThreadCount; i++) {
    threads.at(i) = std::jthread([&stage, &threadsLeft, &refused, i] {
      AskFrom(stage, i * kAsksEach, refused);
      threadsLeft--;
    });
  }
  while (threadsLeft > 0) {
    stage.AdvanceIfWoken();
  }
  stage.exchanges.Advance();
  stage.exchanges.Advance();
  Check(refused == 0, "all were taken");
  Check(stage.edge.running.empty(), "nothing is left with Edge");
  std::map<ExchangeId, int> endsOf;
  for (const ToldEvent& event : stage.told) {
    endsOf[event.id]++;
  }
  for (uint64_t i = 0; i < kThreadCount * kAsksEach; i++) {
    Check(IsGivenUp(i) || endsOf[ExchangeId{i}] == 1,
          "each one waited for ends once");
  }
}

}  // namespace

int main() {
  return RunAll(
      {&TestALoadFromStartToEnd, &TestASiteThatIsNotOpen,
       &TestWhatIsGivenUpBeforeItsTurnNeverLeaves, &TestCancelUnderWay,
       &TestALoadThatEndsAsItBegins, &TestAProfileWithoutAWindow,
       &TestTextsWaitForTheirSocket, &TestTextsForNoSocket,
       &TestATextGivenUpNeverLeaves, &TestASocketThatTakesNoTextAnyMore,
       &TestOneSiteGoesAndTheOtherStays, &TestAProfileThatEnds,
       &TestWhatIsOverIsNotToldAgain, &TestClose, &TestWhatIsAbandonedIsSilent,
       &TestTheLastOrganization, &TestManyThreads});
}
