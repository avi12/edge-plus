// last_organization.h — the organization the user last used on claude.ai, which
// the site keeps in a cookie. That one cookie can be asked for and no other: its
// name and its site are constants in here, no function takes another, and Edge's
// network process drops the other cookies before it answers.
#pragma once
#include <cstdint>
#include <functional>
#include <memory>
#include <string>
#include <string_view>
#include <utility>
#include "edge/api/binding.h"
#include "edge/api/callback.h"
#include "edge/api/memory.h"
#include "edge/api/network/mojo_objects.h"
#include "edge/api/network/organization_id.h"
#include "edge/api/network/site_request.h"
#include "edge/api/page/navigation.h"
#include "edge/api/strings.h"
#include "edge/api/window/profile_kind.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

// Gets the organization's id, or nothing when the profile has none. The
// characters last for the call.
using LastOrganizationAnswer = std::function<void(std::string_view value)>;

// One question for that cookie, and the pipe it goes through. Edge's callback
// owns it: it lasts until the answer came, or until the pipe broke.
class LastOrganizationQuestion {
 public:
  explicit LastOrganizationQuestion(LastOrganizationAnswer answer)
      : answer_(std::move(answer)) {
  }
  // Whatever ended the question before an answer: there is none.
  ~LastOrganizationQuestion() {
    Answer({});
    using ResetFn = void(__fastcall*)(void*);
    Callable<ResetFn>(edge155::rva::MojoRemote_reset)(cookies_);
  }
  LastOrganizationQuestion(const LastOrganizationQuestion&) = delete;
  LastOrganizationQuestion& operator=(const LastOrganizationQuestion&) = delete;
  LastOrganizationQuestion(LastOrganizationQuestion&&) = delete;
  LastOrganizationQuestion& operator=(LastOrganizationQuestion&&) = delete;

  // Asks in the regular profile `browserContext`.
  static void Ask(void* browserContext, LastOrganizationAnswer answer) {
    const auto question =
        std::make_shared<LastOrganizationQuestion>(std::move(answer));
    if (!IsRegularProfile(browserContext)) {
      return;
    }
    const Site site;
    if (!site.IsWhole()) {
      return;
    }
    void* manager = question->Connect(browserContext, site);
    if (!manager) {
      return;
    }
    Send(manager, site, MakeCallback([question](const void* cookies) {
           question->Answer(OrganizationIn(cookies));
         }));
  }

 private:
  static constexpr std::string_view kAddress = "https://claude.ai/";
  static constexpr std::string_view kCookieName = "lastActiveOrg";
  static_assert(kCookieName.size() <= kStdStringInlineCapacity);

  // claude.ai as Edge names it: an address, its origin, and a page of it.
  struct Site {
    OwnedGurl address{kAddress};
    OwnedOrigin origin{address};
    SameSiteIsolationInfo isolation{origin};

    [[nodiscard]] bool IsWhole() const {
      return Contents() != nullptr;
    }
    [[nodiscard]] const void* SiteForCookies() const {
      return SubobjectAt(Contents(),
                         edge155::off::ISOLATIONINFO_CONTENTS_site_for_cookies);
    }

   private:
    [[nodiscard]] const void* Contents() const {
      return Field<const void*>(isolation.Get(), 0);
    }
  };

  // Has Edge connect `cookies_` to a cookie manager for claude.ai alone; returns
  // it, null when it could not.
  void* Connect(void* browserContext, const Site& site) {
    const void* storage = StorageOf(browserContext);
    if (!storage) {
      return nullptr;
    }
    alignas(8) uint8_t receiver[edge155::off::PendingReceiver_size] = {};
    using BindFn = void(__fastcall*)(void*, void*, void* taskRunner);
    Callable<BindFn>(edge155::rva::RestrictedCookieManagerRemote_BindNewPipe)(
        cookies_, receiver, nullptr);
    PendingMojoPipe noObserver;
    using CreateFn = void(__fastcall*)(
        const void*, int32_t role, const void* origin, const void* isolation,
        bool isServiceWorker, int32_t process, int32_t frame, bool, uint8_t,
        uint8_t, void* receiver, PendingMojoPipe* observer);
    Callable<CreateFn>(
        edge155::rva::StoragePartitionImpl_CreateRestrictedCookieManager)(
        storage, edge155::off::RESTRICTEDCOOKIEMANAGER_role_network,
        site.origin.Get(), site.isolation.Get(), false,
        edge155::off::RESTRICTEDCOOKIEMANAGER_no_process,
        edge155::off::RESTRICTEDCOOKIEMANAGER_no_frame, false, 0, 0, receiver,
        &noObserver);
    return Field<void*>(cookies_, edge155::off::MOJOREMOTE_proxy);
  }

  // Asks `manager` for the one cookie; Edge owns `callback` from here.
  static void Send(void* manager, const Site& site, const void* callback) {
    alignas(8)
        uint8_t options[edge155::off::CookieManagerGetOptionsPtr_size] = {};
    FillEmptyStdString(
        SubobjectAt(options, edge155::off::COOKIEGETOPTIONS_name), kCookieName);
    Field<int32_t>(options, edge155::off::COOKIEGETOPTIONS_match_type) =
        edge155::off::COOKIEGETOPTIONS_match_equals;
    Field<int32_t>(options, edge155::off::COOKIEGETOPTIONS_state) =
        edge155::off::COOKIEGETOPTIONS_state_set;
    using AskFn = void(__fastcall*)(
        void*, const void* address, const void* siteForCookies,
        const void* topFrameOrigin, StorageAccessStatus, void* options,
        bool isAdTagged, bool shouldApplyDevtoolsOverrides,
        bool shouldBlockThirdParty, const void** callback);
    Callable<AskFn>(edge155::rva::RestrictedCookieManagerProxy_GetAllForUrl)(
        manager, site.address.Get(), site.SiteForCookies(), site.origin.Get(),
        StorageAccessStatus::kNone, options, false, false, false, &callback);
  }

  // The organization that `cookies`, a std::vector<net::CookieWithAccessResult>,
  // names: the value of the first with the cookie's name, or empty. Of any
  // other, which Edge has no reason to send, the value stays unread.
  [[nodiscard]] static std::string OrganizationIn(const void* cookies) {
    const auto* cookie =
        Field<const uint8_t*>(cookies, edge155::off::COOKIEVECTOR_data);
    const auto count =
        Field<uint64_t>(cookies, edge155::off::COOKIEVECTOR_size);
    for (uint64_t i = 0; i < count; i++) {
      const bool isLastOrganization =
          LibcxxStringCharacters<char>(
              SubobjectAt(cookie, edge155::off::COOKIE_name)) == kCookieName;
      if (isLastOrganization) {
        return OrganizationOf(cookie);
      }
      cookie += edge155::off::CookieWithAccessResult_size;
    }
    return {};
  }

  [[nodiscard]] static std::string OrganizationOf(const void* cookie) {
    alignas(8) uint8_t value[sizeof(StdStringView)] = {};
    using ValueFn = void*(__fastcall*)(const void*, void*);
    Callable<ValueFn>(edge155::rva::CanonicalCookie_Value)(cookie, value);
    const std::string_view characters = LibcxxStringCharacters<char>(value);
    std::string organization;
    if (IsOrganizationId(characters)) {
      organization = characters;
    }
    if (IsLongString(value)) {
      EdgeDelete(Field<void*>(value, 0));
    }
    return organization;
  }

  // The first call answers; the others say nothing.
  void Answer(std::string_view value) {
    const LastOrganizationAnswer answer = std::exchange(answer_, nullptr);
    if (answer) {
      answer(value);
    }
  }

  LastOrganizationAnswer answer_;
  // A mojo::Remote<network::mojom::RestrictedCookieManager>.
  alignas(8) uint8_t cookies_[edge155::off::MojoRemote_size] = {};
};

// Asks the regular profile `browserContext` which organization its user last
// used on claude.ai. `answer` is called once, on the UI thread, maybe before
// this returns: with the id, or with nothing when there is none, when it is no
// uuid, when the profile is no regular one, or when the network process went
// away first. It may come after the profile's end, and never when Edge quits
// meanwhile. UI thread only.
inline void AskLastOrganization(void* browserContext,
                                LastOrganizationAnswer answer) {
  LastOrganizationQuestion::Ask(browserContext, std::move(answer));
}

}  // namespace edgeplus::edge
