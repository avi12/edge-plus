// profile_kind.h — what kind of profile a BrowserContext is, and which regular
// profile an InPrivate one belongs to. UI thread only.
#pragma once
#include "core/address.h"
#include "edge/api/binding.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

// An InPrivate window's profile. A Guest session's is not one.
[[nodiscard]] inline bool IsPrivateProfile(const void* browserContext) {
  using KindFn = bool(__fastcall*)(const void*);
  return browserContext != nullptr &&
         Callable<KindFn>(edge155::rva::Profile_IsIncognitoProfile)(
             browserContext);
}

// Whether `browserContext` is a profile of the user's own: not InPrivate, not
// Guest, not one that Edge made for itself.
[[nodiscard]] inline bool IsRegularProfile(const void* browserContext) {
  using KindFn = bool(__fastcall*)(const void*);
  return browserContext != nullptr &&
         Callable<KindFn>(edge155::rva::Profile_IsRegularProfile)(
             browserContext);
}

// The regular profile behind the InPrivate `browserContext`: the one whose
// sign-in its voices may use. Null when `browserContext` is no InPrivate profile
// or what is behind it is no regular one.
[[nodiscard]] inline void* RegularProfileBehind(const void* browserContext) {
  if (!IsPrivateProfile(browserContext)) {
    return nullptr;
  }
  const void* original = Field<const void*>(
      browserContext, edge155::off::OFFTHERECORDPROFILE_original_profile);
  return IsRegularProfile(original) ? FromAddress<void*>(AddressOf(original))
                                    : nullptr;
}

}  // namespace edgeplus::edge
