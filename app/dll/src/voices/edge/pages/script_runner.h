// script_runner.h — pure: opens a page of a service's site for the scripts of a
// profile, waits until it can run one, and answers every request exactly once.
// Each site has its own page for each profile. Edge's side of it is behind
// `Pages` (page_source.h). One thread.
//
// A page is closed after five minutes without a request.
#pragma once
#include <algorithm>
#include <cstdint>
#include <functional>
#include <list>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>
#include "voices/edge/pages/page_source.h"
#include "voices/edge/engine/speech_engine.g.h"

namespace edgeplus::voices::service_pages {

// A script to run, and whether a page may be opened for it.
struct WantedScript {
  PageKey page{};
  ScriptRequestId id{};
  std::string script;
  PageNeed need = PageNeed::kOpenIfNone;
};

inline constexpr uint64_t kIdleMilliseconds = 5ULL * 60 * 1000;
inline constexpr uint64_t kLoadMilliseconds = 5'000;
inline constexpr uint64_t kLoadPollMilliseconds = 50;
inline constexpr uint64_t kAnswerMilliseconds = 3'000;

// Tells a page of the site from the error page Edge shows under its address.
inline constexpr std::string_view kOriginScript = "location.origin";

template <PageSource Pages>
class ScriptRunner : public std::enable_shared_from_this<ScriptRunner<Pages>> {
 public:
  using Answer =
      std::function<void(ScriptRequestId, ScriptOutcome, const std::string&)>;

  using Wake = std::function<void()>;

  // Held by a std::shared_ptr: a page may answer after the runner is gone.
  // `wake` asks for an Advance soon; it must not call it itself.
  ScriptRunner(Pages pages, Answer answer, Wake wake)
      : pages_(std::move(pages)),
        answer_(std::move(answer)),
        wake_(std::move(wake)) {
  }

  // The script runs from the next Advance on.
  void Ask(WantedScript wanted, uint64_t now) {
    const Session* current = FindSession(wanted.page);
    // One that waits for its page still has the script before this one to run.
    const bool isInUse =
        current != nullptr &&
        (current->stage != Stage::kNoPage || !current->requests.empty());
    const bool isWithoutPage =
        wanted.need == PageNeed::kAlreadyInUse && !isInUse;
    if (isWithoutPage) {
      answer_(wanted.id, ScriptOutcome::kNoPage, {});
      return;
    }
    Session& session = SessionOf(wanted.page);
    session.lastRequest = now;
    session.requests.push_back(
        {.id = wanted.id, .script = std::move(wanted.script)});
  }

  // Does what has become possible or due. Called again when WakeAfter says.
  void Advance(uint64_t now) {
    now_ = std::max(now_, now);
    for (Session& session : sessions_) {
      AdvanceSession(session);
    }
    std::erase_if(sessions_, [this](const Session& session) {
      return session.requests.empty() && IsIdle(session);
    });
  }

  // In how many milliseconds Advance is due; nullopt when nothing is left to
  // wait for.
  [[nodiscard]] std::optional<uint64_t> WakeAfter() const {
    std::optional<uint64_t> soonest;
    for (const Session& session : sessions_) {
      const uint64_t due = DueTime(session);
      const uint64_t wait = due > now_ ? due - now_ : 0;
      soonest = std::min(soonest.value_or(wait), wait);
    }
    return soonest;
  }

  // Its profile is about to go, which its pages must not outlive.
  void EndProfile(ProfileId profile) {
    // A page without a session is closed too.
    for (const Site site : kSites) {
      pages_.Close({.site = site, .profile = profile});
    }
    EndWhere(
        [profile](const PageKey& page) {
          return page.profile == profile;
        },
        ScriptOutcome::kPageGone);
  }

  // Before End, when Edge can be touched.
  void ClosePages() {
    for (const Session& session : sessions_) {
      pages_.Close(session.page);
    }
  }

  // Answers everything that is left, touching no page. Usable again after.
  void End(ScriptOutcome outcome) {
    std::list<Session> ended;
    ended.swap(sessions_);
    for (Session& session : ended) {
      AnswerAll(session, outcome);
    }
  }

  // The pages of one site are closed and what is left of their scripts is
  // answered; the other sites go on.
  void EndSite(Site site, ScriptOutcome outcome) {
    EndWhere(
        [site](const PageKey& page) {
          return page.site == site;
        },
        outcome);
  }

 private:
  enum class Stage : uint8_t {
    kNoPage,
    kLoading,
    // Asked for its origin.
    kChecking,
    kReady
  };

  struct Request {
    ScriptRequestId id{};
    std::string script;
    // When it is given up; nullopt until it runs.
    std::optional<uint64_t> deadline;
  };

  // What one profile's voices are doing.
  struct Session {
    PageKey page{};
    // Tells the pages it had from each other, for answers that come late.
    uint64_t pageNumber = 0;
    Stage stage = Stage::kNoPage;
    // Of kLoading and kChecking.
    uint64_t stageDeadline = 0;
    uint64_t lastRequest = 0;
    std::vector<Request> requests;
  };

  // The sessions whose page is `isEnded`: their pages are closed and their
  // requests answered with `outcome`.
  template <class Predicate>
  void EndWhere(Predicate isEnded, ScriptOutcome outcome) {
    std::list<Session> ended;
    for (auto session = sessions_.begin(); session != sessions_.end();) {
      const auto next = std::next(session);
      if (isEnded(session->page)) {
        ended.splice(ended.end(), sessions_, session);
      }
      session = next;
    }
    for (Session& session : ended) {
      pages_.Close(session.page);
      AnswerAll(session, outcome);
    }
  }

  // A list, since a script's answer finds its session while others come and go.
  [[nodiscard]] Session& SessionOf(PageKey page) {
    if (Session* session = FindSession(page)) {
      return *session;
    }
    return sessions_.emplace_back(Session{.page = page});
  }

  [[nodiscard]] Session* FindSession(PageKey page) {
    const auto found = std::ranges::find(sessions_, page, &Session::page);
    return found == sessions_.end() ? nullptr : &*found;
  }

  [[nodiscard]] bool IsIdle(const Session& session) const {
    return now_ >= session.lastRequest + kIdleMilliseconds;
  }

  [[nodiscard]] uint64_t DueTime(const Session& session) const {
    if (session.stage == Stage::kLoading) {
      return std::min(session.stageDeadline, now_ + kLoadPollMilliseconds);
    }
    if (session.stage == Stage::kChecking) {
      return session.stageDeadline;
    }
    uint64_t due = session.lastRequest + kIdleMilliseconds;
    for (const Request& request : session.requests) {
      due = std::min(due, request.deadline.value_or(now_));
    }
    return due;
  }

  void AdvanceSession(Session& session) {
    GiveUpLateScripts(session);
    NoticeLostPage(session);
    const bool isOver = session.requests.empty() && IsIdle(session);
    if (isOver) {
      pages_.Close(session.page);
      return;
    }
    GiveUpLatePage(session);
    const bool needsPage =
        session.stage == Stage::kNoPage && !session.requests.empty();
    if (needsPage) {
      TakePage(session);
    }
    if (session.stage == Stage::kLoading) {
      CheckLoadedPage(session);
    }
    if (session.stage == Stage::kReady) {
      RunWaiting(session);
    }
  }

  // A page that leaves one script without an answer is not asked again.
  void GiveUpLateScripts(Session& session) {
    std::vector<ScriptRequestId> late;
    std::erase_if(session.requests, [&](const Request& request) {
      const bool isLate = request.deadline && *request.deadline <= now_;
      if (isLate) {
        late.push_back(request.id);
      }
      return isLate;
    });
    if (late.empty()) {
      return;
    }
    LeavePage(session);
    for (const ScriptRequestId id : late) {
      answer_(id, ScriptOutcome::kTimedOut, {});
    }
    AnswerRunning(session, ScriptOutcome::kPageGone);
  }

  void NoticeLostPage(Session& session) {
    const bool isLost =
        session.stage != Stage::kNoPage &&
        pages_.ConditionOf(session.page) == PageCondition::kGone;
    if (!isLost) {
      return;
    }
    // Opening another at once could go on for ever.
    if (session.stage != Stage::kReady) {
      RefusePage(session);
      return;
    }
    LeavePage(session);
    AnswerRunning(session, ScriptOutcome::kPageGone);
  }

  void GiveUpLatePage(Session& session) {
    const bool isWaitingForPage =
        session.stage == Stage::kLoading || session.stage == Stage::kChecking;
    const bool isLate = isWaitingForPage && session.stageDeadline <= now_;
    if (isLate) {
      RefusePage(session);
    }
  }

  void RefusePage(Session& session) {
    LeavePage(session);
    AnswerAll(session, ScriptOutcome::kNoPage);
  }

  void LeavePage(Session& session) {
    session.stage = Stage::kNoPage;
    pages_.Close(session.page);
  }

  void TakePage(Session& session) {
    if (!pages_.Open(session.page)) {
      AnswerAll(session, ScriptOutcome::kNoPage);
      return;
    }
    session.pageNumber = ++lastPageNumber_;
    session.stage = Stage::kLoading;
    session.stageDeadline = now_ + kLoadMilliseconds;
  }

  void CheckLoadedPage(Session& session) {
    const bool isLoaded =
        pages_.ConditionOf(session.page) == PageCondition::kLoaded;
    if (!isLoaded) {
      return;
    }
    session.stage = Stage::kChecking;
    pages_.Run(session.page, std::string(kOriginScript),
               [weak = this->weak_from_this(), page = session.page,
                pageNumber = session.pageNumber](const ScriptValue& origin) {
                 if (const auto self = weak.lock()) {
                   self->FinishCheck(page, pageNumber, origin);
                 }
               });
  }

  void FinishCheck(PageKey page, uint64_t pageNumber,
                   const ScriptValue& origin) {
    Session* session = FindSession(page);
    const bool isAwaited = session != nullptr &&
                           session->stage == Stage::kChecking &&
                           session->pageNumber == pageNumber;
    if (!isAwaited) {
      return;
    }
    const bool isOfSite = origin == SiteOrigin(page.site);
    if (isOfSite) {
      session->stage = Stage::kReady;
    } else {
      // The next Advance refuses it: it can't be closed inside its own script.
      session->stageDeadline = 0;
    }
    wake_();
  }

  void RunWaiting(Session& session) {
    for (Request& request : session.requests) {
      if (request.deadline) {
        continue;
      }
      request.deadline = now_ + kAnswerMilliseconds;
      pages_.Run(session.page, request.script,
                 [weak = this->weak_from_this(), page = session.page,
                  id = request.id](const ScriptValue& value) {
                   if (const auto self = weak.lock()) {
                     self->FinishScript(page, id, value);
                   }
                 });
      request.script.clear();
    }
  }

  // An answer to a request that was given up finds it gone.
  void FinishScript(PageKey page, ScriptRequestId id,
                    const ScriptValue& value) {
    Session* session = FindSession(page);
    if (!session) {
      return;
    }
    const bool isAwaited =
        std::erase_if(session->requests, [id](const Request& request) {
          return request.id == id && request.deadline.has_value();
        }) != 0;
    if (!isAwaited) {
      return;
    }
    answer_(id, value ? ScriptOutcome::kAnswered : ScriptOutcome::kNoString,
            value.value_or(std::string()));
  }

  void AnswerRunning(Session& session, ScriptOutcome outcome) {
    std::vector<ScriptRequestId> ended;
    std::erase_if(session.requests, [&ended](const Request& request) {
      if (request.deadline) {
        ended.push_back(request.id);
      }
      return request.deadline.has_value();
    });
    for (const ScriptRequestId id : ended) {
      answer_(id, outcome, {});
    }
  }

  void AnswerAll(Session& session, ScriptOutcome outcome) {
    const std::vector<Request> ended = std::exchange(session.requests, {});
    for (const Request& request : ended) {
      answer_(request.id, outcome, {});
    }
  }

  Pages pages_;
  Answer answer_;
  Wake wake_;
  std::list<Session> sessions_;
  uint64_t now_ = 0;
  uint64_t lastPageNumber_ = 0;
};

}  // namespace edgeplus::voices::service_pages
