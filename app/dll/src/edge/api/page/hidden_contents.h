// hidden_contents.h — a page of our own that is in no tab strip and no window:
// a content::WebContents with no delegate and none of the browser's tab helpers,
// so nothing of Edge lists, shows, saves or restores it. Edge has many of its
// own kind. UI thread only.
//
// It must not outlive its browser context (profile_end.h).
#pragma once
#include <cstdint>
#include <memory>
#include "edge/api/binding.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

struct ContentsDeleter {
  void operator()(void* webContents) const {
    constexpr uint32_t kIsFreed = 1;
    using DtorFn = void*(__fastcall*)(void*, uint32_t);
    Callable<DtorFn>(edge155::rva::WebContentsImpl_deleting_dtor)(webContents,
                                                                  kIsFreed);
  }
};
using OwnedContents = std::unique_ptr<void, ContentsDeleter>;

// An empty page of the profile `browserContext`, hidden from its first moment.
[[nodiscard]] inline OwnedContents CreateHiddenContents(void* browserContext) {
  // base::Location: only names the creator in traces, and may name nobody.
  alignas(16) const uint8_t nowhere[edge155::off::Location_size] = {};
  alignas(16) uint8_t params[edge155::off::CREATEPARAMS_size] = {};
  using ParamsFn = void*(__fastcall*)(void*, void*, const void*);
  Callable<ParamsFn>(edge155::rva::WebContents_CreateParams_ctor)(
      params, browserContext, nowhere);
  Field<bool>(params, edge155::off::CREATEPARAMS_initially_hidden) = true;
  void* created = nullptr;
  using CreateFn = void*(__fastcall*)(void**, const void*);
  Callable<CreateFn>(edge155::rva::WebContents_Create)(&created, params);
  using DtorFn = void(__fastcall*)(void*);
  Callable<DtorFn>(edge155::rva::WebContents_CreateParams_dtor)(params);
  return OwnedContents(created);
}

}  // namespace edgeplus::edge
