// site_request.h — what every request to a site has in common: the profile's
// storage it goes through, and the site as Edge's network code names it. UI
// thread only.
#pragma once
#include <cstdint>
#include "edge/api/binding.h"
#include "edge/api/page/navigation.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

// The content::StoragePartition of a profile's own pages: its cookies and its
// connections. Null for one that is going away.
[[nodiscard]] inline const void* StorageOf(void* browserContext) {
  using StorageFn = const void*(__fastcall*)(void*);
  return Callable<StorageFn>(
      edge155::rva::BrowserContext_GetDefaultStoragePartition)(browserContext);
}

// A url::Origin of ours, to hand to Edge by address.
class OwnedOrigin {
 public:
  explicit OwnedOrigin(const OwnedGurl& address) {
    using CreateFn = void*(__fastcall*)(void*, const void*);
    Callable<CreateFn>(edge155::rva::Origin_Create)(origin_, address.Get());
  }
  ~OwnedOrigin() {
    using DtorFn = void(__fastcall*)(void*);
    Callable<DtorFn>(edge155::rva::Origin_dtor)(origin_);
  }
  OwnedOrigin(const OwnedOrigin&) = delete;
  OwnedOrigin& operator=(const OwnedOrigin&) = delete;
  OwnedOrigin(OwnedOrigin&&) = delete;
  OwnedOrigin& operator=(OwnedOrigin&&) = delete;

  [[nodiscard]] const void* Get() const {
    return origin_;
  }

 private:
  alignas(16) uint8_t origin_[edge155::off::Origin_size] = {};
};

// The net::IsolationInfo of a request that a site makes to itself.
class SameSiteIsolationInfo {
 public:
  explicit SameSiteIsolationInfo(const OwnedOrigin& origin) {
    using CreateFn = void*(__fastcall*)(void*, const void*);
    Callable<CreateFn>(edge155::rva::IsolationInfo_CreateForInternalRequest)(
        info_, origin.Get());
  }
  ~SameSiteIsolationInfo() {
    using DtorFn = void(__fastcall*)(void*);
    Callable<DtorFn>(edge155::rva::IsolationInfo_dtor)(info_);
  }
  SameSiteIsolationInfo(const SameSiteIsolationInfo&) = delete;
  SameSiteIsolationInfo& operator=(const SameSiteIsolationInfo&) = delete;
  SameSiteIsolationInfo(SameSiteIsolationInfo&&) = delete;
  SameSiteIsolationInfo& operator=(SameSiteIsolationInfo&&) = delete;

  [[nodiscard]] const void* Get() const {
    return info_;
  }

 private:
  alignas(8) uint8_t info_[edge155::off::IsolationInfo_size] = {};
};

// net::StorageAccessApiStatus.
enum class StorageAccessStatus : int32_t {
  kNone = 0
};

}  // namespace edgeplus::edge
