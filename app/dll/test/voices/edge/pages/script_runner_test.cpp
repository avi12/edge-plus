// script_runner_test.cpp — unit tests for running scripts in the pages of the
// services' sites (claude.ai, chatgpt.com), with a stand-in for Edge.
#include "voices/edge/pages/script_runner.h"

#include <cstdint>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "check.h"

namespace {

using edgeplus::test::Check;
using edgeplus::test::RunAll;
using edgeplus::voices::PageNeed;
using edgeplus::voices::ProfileId;
using edgeplus::voices::ScriptOutcome;
using edgeplus::voices::ScriptRequestId;
using edgeplus::voices::Site;
using edgeplus::voices::SiteOrigin;
using edgeplus::voices::service_pages::kAnswerMilliseconds;
using edgeplus::voices::service_pages::kIdleMilliseconds;
using edgeplus::voices::service_pages::kLoadMilliseconds;
using edgeplus::voices::service_pages::kOriginScript;
using edgeplus::voices::service_pages::PageCondition;
using edgeplus::voices::service_pages::PageKey;
using edgeplus::voices::service_pages::ScriptRunner;
using edgeplus::voices::service_pages::ScriptValue;
using edgeplus::voices::service_pages::ScriptValueHandler;

constexpr PageKey kNormal{.site = Site::kClaude, .profile = ProfileId{1}};
constexpr PageKey kPrivate{.site = Site::kClaude, .profile = ProfileId{2}};
// The same profile as kNormal, at the other site.
constexpr PageKey kNormalAtChatgpt{.site = Site::kChatgpt,
                                   .profile = ProfileId{1}};
constexpr ScriptRequestId kFirst{1};
constexpr ScriptRequestId kSecond{2};

struct RunScript {
  PageKey page{};
  std::string script;
  ScriptValueHandler handler;
};

struct FakeEdge {
  std::map<PageKey, PageCondition> pages;
  std::vector<RunScript> scripts;
  int openedCount = 0;
  bool canOpen = true;
  PageCondition conditionOnceOpen = PageCondition::kLoaded;
  bool isInHandler = false;
};

class FakePages {
 public:
  explicit FakePages(FakeEdge& edge) : edge_(&edge) {
  }
  [[nodiscard]] bool Open(PageKey page) {
    edge_->openedCount++;
    if (edge_->canOpen) {
      edge_->pages[page] = edge_->conditionOnceOpen;
    }
    return edge_->canOpen;
  }
  [[nodiscard]] PageCondition ConditionOf(PageKey page) const {
    const auto found = edge_->pages.find(page);
    return found == edge_->pages.end() ? PageCondition::kGone : found->second;
  }
  void Run(PageKey page, const std::string& script,
           ScriptValueHandler handler) {
    edge_->scripts.push_back(
        {.page = page, .script = script, .handler = std::move(handler)});
  }
  void Close(PageKey page) {
    Check(!edge_->isInHandler, "no page is closed inside its own script");
    edge_->pages.erase(page);
  }

 private:
  FakeEdge* edge_;
};

struct GivenAnswer {
  ScriptRequestId id{};
  ScriptOutcome outcome = ScriptOutcome::kClosed;
  std::string text;
};

// The runner with its stand-ins and a clock, driven as the bridge drives it.
struct Stage {
  FakeEdge edge;
  std::vector<GivenAnswer> answers;
  bool isWoken = false;
  uint64_t now = 1'000;
  std::shared_ptr<ScriptRunner<FakePages>> runner =
      std::make_shared<ScriptRunner<FakePages>>(
          FakePages(edge),
          [this](ScriptRequestId id, ScriptOutcome outcome,
                 const std::string& text) {
            answers.push_back({.id = id, .outcome = outcome, .text = text});
          },
          [this] {
            isWoken = true;
          });

  void Ask(PageKey page, ScriptRequestId id, const std::string& script,
           PageNeed need = PageNeed::kOpenIfNone) const {
    runner->Ask({.page = page, .id = id, .script = script, .need = need}, now);
    runner->Advance(now);
  }
  void Pass(uint64_t milliseconds) {
    now += milliseconds;
    runner->Advance(now);
  }
  // The oldest script that waits says `value`.
  void Reply(const ScriptValue& value) {
    Check(!edge.scripts.empty(), "a script waits for its answer");
    const RunScript script = std::move(edge.scripts.front());
    edge.scripts.erase(edge.scripts.begin());
    edge.isInHandler = true;
    script.handler(value);
    edge.isInHandler = false;
    if (std::exchange(isWoken, false)) {
      runner->Advance(now);
    }
  }
  void ConfirmOrigin(Site site = Site::kClaude) {
    Check(!edge.scripts.empty() && edge.scripts.front().script == kOriginScript,
          "the page is asked for its origin first");
    Reply(std::string(SiteOrigin(site)));
  }
  void CheckOnlyAnswer(ScriptRequestId id, ScriptOutcome outcome,
                       const char* what) {
    const bool isAsExpected = answers.size() == 1 && answers.front().id == id &&
                              answers.front().outcome == outcome;
    Check(isAsExpected, what, std::to_string(answers.size()));
    answers.clear();
  }
};

void TestOpensOnePageAndAnswers() {
  Stage stage;
  stage.edge.conditionOnceOpen = PageCondition::kLoading;
  stage.Ask(kNormal, kFirst, "one");
  stage.Ask(kNormal, kSecond, "two");
  Check(stage.edge.openedCount == 1, "one page for both");
  Check(stage.edge.scripts.empty(), "nothing runs in a page that loads");
  stage.edge.pages[kNormal] = PageCondition::kLoaded;
  stage.Pass(1);
  stage.ConfirmOrigin();
  Check(stage.edge.scripts.size() == 2, "both run once it is ready");
  stage.Reply("answer");
  Check(stage.answers.front().text == "answer", "the text comes back");
  stage.CheckOnlyAnswer(kFirst, ScriptOutcome::kAnswered, "the first");
  stage.Reply(std::nullopt);
  stage.CheckOnlyAnswer(kSecond, ScriptOutcome::kNoString, "the second");
}

void TestNeverCrossesProfiles() {
  Stage stage;
  stage.Ask(kNormal, kFirst, "one");
  stage.Ask(kPrivate, kSecond, "two");
  Check(stage.edge.openedCount == 2, "each profile gets its own page");
  Check(stage.edge.scripts.front().page == kNormal, "the first in its own");
  Check(stage.edge.scripts.back().page == kPrivate, "and the second too");
}

void TestProfileThatEnds() {
  Stage stage;
  stage.Ask(kNormal, kFirst, "one");
  stage.Ask(kPrivate, kSecond, "two");
  stage.runner->EndProfile(kPrivate.profile);
  stage.CheckOnlyAnswer(kSecond, ScriptOutcome::kPageGone, "its script ends");
  Check(!stage.edge.pages.contains(kPrivate), "its page is closed at once");
  Check(stage.edge.pages.contains(kNormal), "the other one stays");
  stage.runner->EndProfile(kPrivate.profile);
  Check(stage.answers.empty(), "a second time does nothing");
  stage.edge.pages[kPrivate] = PageCondition::kLoading;
  stage.runner->EndProfile(kPrivate.profile);
  Check(!stage.edge.pages.contains(kPrivate), "nor is a stray page left");
}

void TestNoPageToBeHad() {
  Stage stage;
  stage.edge.canOpen = false;
  stage.Ask(kNormal, kFirst, "one");
  stage.CheckOnlyAnswer(kFirst, ScriptOutcome::kNoPage, "no window");

  stage.edge.canOpen = true;
  stage.edge.conditionOnceOpen = PageCondition::kLoading;
  stage.Ask(kNormal, kFirst, "one");
  stage.Pass(kLoadMilliseconds);
  stage.CheckOnlyAnswer(kFirst, ScriptOutcome::kNoPage, "it never loads");
  Check(stage.edge.pages.empty(), "and its page is closed");

  stage.edge.conditionOnceOpen = PageCondition::kLoaded;
  stage.Ask(kNormal, kFirst, "one");
  stage.Reply("chrome-error://chromewebdata");
  stage.CheckOnlyAnswer(kFirst, ScriptOutcome::kNoPage, "an error page");
  Check(stage.edge.pages.empty(), "is closed too");
}

void TestClosedWhileLoadingOpensNoOther() {
  Stage stage;
  stage.edge.conditionOnceOpen = PageCondition::kLoading;
  stage.Ask(kNormal, kFirst, "one");
  stage.edge.pages.clear();
  stage.Pass(1);
  stage.CheckOnlyAnswer(kFirst, ScriptOutcome::kNoPage, "given up");
  Check(stage.edge.openedCount == 1, "no second page");
}

void TestPageLostWhileAScriptRuns() {
  Stage stage;
  stage.Ask(kNormal, kFirst, "one");
  stage.ConfirmOrigin();
  stage.edge.pages[kNormal] = PageCondition::kGone;
  stage.Ask(kNormal, kSecond, "two");
  stage.CheckOnlyAnswer(kFirst, ScriptOutcome::kPageGone, "the running one");
  Check(stage.edge.openedCount == 2, "the next gets a new page");
}

void TestScriptWithoutAnAnswer() {
  Stage stage;
  stage.Ask(kNormal, kFirst, "one");
  stage.ConfirmOrigin();
  Check(stage.runner->WakeAfter() == kAnswerMilliseconds, "wakes to give up");
  stage.Pass(kAnswerMilliseconds);
  stage.CheckOnlyAnswer(kFirst, ScriptOutcome::kTimedOut, "given up");
  stage.Reply("late");
  Check(stage.answers.empty(), "a late answer is dropped");
}

void TestClosesItsPageWhenIdle() {
  Stage stage;
  stage.Ask(kNormal, kFirst, "one");
  stage.ConfirmOrigin();
  stage.Reply("answer");
  Check(stage.runner->WakeAfter() == kIdleMilliseconds, "one wake is left");
  stage.Pass(kIdleMilliseconds - 1);
  Check(stage.edge.pages.size() == 1, "not a moment early");
  stage.Pass(1);
  Check(stage.edge.pages.empty(), "closed");
  Check(!stage.runner->WakeAfter(), "and nothing wakes any more");
}

void TestAScriptThatOpensNoPage() {
  Stage stage;
  stage.Ask(kNormal, kFirst, "one", PageNeed::kAlreadyInUse);
  stage.CheckOnlyAnswer(kFirst, ScriptOutcome::kNoPage, "none was in use");
  Check(stage.edge.openedCount == 0, "and none is opened");
  Check(!stage.runner->WakeAfter(), "nothing to wait for");
  stage.Ask(kNormal, kFirst, "one");
  stage.Ask(kNormal, kSecond, "two", PageNeed::kAlreadyInUse);
  stage.ConfirmOrigin();
  Check(stage.edge.scripts.size() == 2, "both run in the page of the first");
}

void TestAStopRightBehindItsStart() {
  Stage stage;
  // Both arrive before the runner looks at either.
  stage.runner->Ask({.page = kNormal, .id = kFirst, .script = "start"},
                    stage.now);
  stage.Ask(kNormal, kSecond, "stop", PageNeed::kAlreadyInUse);
  Check(stage.answers.empty(), "the stop waits with its start");
  stage.ConfirmOrigin();
  const bool isInOrder = stage.edge.scripts.size() == 2 &&
                         stage.edge.scripts.front().script == "start" &&
                         stage.edge.scripts.back().script == "stop";
  Check(isInOrder, "and runs right behind it");
}

void TestEndAnswersEverything() {
  Stage stage;
  stage.Ask(kNormal, kFirst, "one");
  stage.runner->ClosePages();
  Check(stage.edge.pages.empty(), "its page is closed");
  stage.runner->End(ScriptOutcome::kClosed);
  stage.CheckOnlyAnswer(kFirst, ScriptOutcome::kClosed, "the one that waited");
  Check(!stage.runner->WakeAfter(), "nothing wakes");
  stage.Reply(std::string(SiteOrigin(Site::kClaude)));
  Check(stage.edge.scripts.empty(), "its script never runs");
}

void TestAnswerAfterTheRunnerIsGone() {
  Stage stage;
  stage.Ask(kNormal, kFirst, "one");
  stage.runner.reset();
  stage.edge.scripts.front().handler(std::string(SiteOrigin(Site::kClaude)));
  Check(stage.answers.empty(), "nobody is told");
}

void TestEachSiteHasItsOwnPage() {
  Stage stage;
  stage.Ask(kNormal, kFirst, "one");
  stage.Ask(kNormalAtChatgpt, kSecond, "two");
  Check(stage.edge.openedCount == 2, "a page for each site of a profile");
  stage.ConfirmOrigin(Site::kClaude);
  stage.ConfirmOrigin(Site::kChatgpt);
  Check(stage.edge.scripts.size() == 2, "both run");
  Check(stage.edge.scripts.front().page == kNormal, "the first at its site");
  Check(stage.edge.scripts.back().page == kNormalAtChatgpt,
        "the second at the other");
}

void TestAPageOfAnotherSiteIsRefused() {
  Stage stage;
  stage.Ask(kNormalAtChatgpt, kFirst, "one");
  // chatgpt.com's page turned out to be claude.ai's.
  stage.ConfirmOrigin(Site::kClaude);
  stage.Pass(1);
  stage.CheckOnlyAnswer(kFirst, ScriptOutcome::kNoPage, "not its own site");
  Check(stage.edge.pages.empty(), "and its page is closed");
}

void TestOneSiteGoesAndTheOtherStays() {
  Stage stage;
  stage.Ask(kNormal, kFirst, "one");
  stage.Ask(kNormalAtChatgpt, kSecond, "two");
  stage.runner->EndSite(Site::kChatgpt, ScriptOutcome::kClosed);
  stage.CheckOnlyAnswer(kSecond, ScriptOutcome::kClosed, "its script ends");
  Check(!stage.edge.pages.contains(kNormalAtChatgpt), "its page is closed");
  Check(stage.edge.pages.contains(kNormal), "the other site's stays");
  Check(stage.answers.empty(), "and its script waits on");
}

void TestAProfileThatEndsTakesBothSites() {
  const Stage stage;
  stage.Ask(kNormal, kFirst, "one");
  stage.Ask(kNormalAtChatgpt, kSecond, "two");
  stage.Ask(kPrivate, ScriptRequestId{3}, "three");
  stage.runner->EndProfile(kNormal.profile);
  Check(stage.answers.size() == 2, "the scripts at both sites end");
  Check(stage.edge.pages.size() == 1 && stage.edge.pages.contains(kPrivate),
        "only the other profile's page is left");
}

}  // namespace

int main() {
  return RunAll(
      {&TestOpensOnePageAndAnswers, &TestProfileThatEnds,
       &TestNeverCrossesProfiles, &TestNoPageToBeHad,
       &TestClosedWhileLoadingOpensNoOther, &TestPageLostWhileAScriptRuns,
       &TestScriptWithoutAnAnswer, &TestClosesItsPageWhenIdle,
       &TestEndAnswersEverything, &TestAStopRightBehindItsStart,
       &TestAScriptThatOpensNoPage, &TestAnswerAfterTheRunnerIsGone,
       &TestEachSiteHasItsOwnPage, &TestAPageOfAnotherSiteIsRefused,
       &TestOneSiteGoesAndTheOtherStays, &TestAProfileThatEndsTakesBothSites});
}
