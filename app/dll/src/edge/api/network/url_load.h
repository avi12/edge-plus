// url_load.h — one HTTP load by Edge's own network code, for a regular profile:
// sent with that profile's cookies as a same-origin fetch of the site, from no
// page. Neither retried nor redirected, and never cached. UI thread only.
//
// It is what Edge's own features use, network::SimpleURLLoader, which hands the
// body over as it arrives to a consumer: here, ours.
#pragma once
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <memory>
#include <string>
#include <string_view>
#include <utility>
#include "core/address.h"
#include "edge/api/binding.h"
#include "edge/api/callback.h"
#include "edge/api/in_flight.h"
#include "edge/api/memory.h"
#include "edge/api/network/site_request.h"
#include "edge/api/page/navigation.h"
#include "edge/api/strings.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

struct UrlLoadRequest {
  void* browserContext;
  // https, of `origin` unless no cookies go along.
  std::string_view address;
  // "https://claude.ai": who asks, and the site whose cookies are its own.
  std::string_view origin;
  // Else nobody's cookies go along and none that comes back is kept, as for a
  // server that is not the site's own.
  bool hasCookies;
  std::string_view method;
  // "Name: value\r\n" lines, which may be none.
  std::string_view headers;
  // Empty for none. Its Content-Type is in `headers`.
  std::string_view body;
};

// Told on the UI thread. It outlives its load, and never ends the load inside a
// call.
class UrlLoadListener {
 public:
  // Its load holds its address.
  UrlLoadListener(const UrlLoadListener&) = delete;
  UrlLoadListener& operator=(const UrlLoadListener&) = delete;
  UrlLoadListener(UrlLoadListener&&) = delete;
  UrlLoadListener& operator=(UrlLoadListener&&) = delete;

  // Also for a 4xx or 5xx. `headerLines` are "name: value\n", the names in lower
  // case, without Set-Cookie.
  virtual void OnHead(int status, std::string_view headerLines) = 0;
  // The body as it arrives, also of a 4xx or 5xx.
  virtual void OnBody(std::string_view bytes) = 0;
  // The last call. 0: the answer came whole. Else one of Edge's net_error_list.h;
  // without an OnHead before it, the site never answered.
  virtual void OnEnd(int netError) = 0;

 protected:
  UrlLoadListener() = default;
  ~UrlLoadListener() = default;
};

namespace url_load {

// net::LOAD_DISABLE_CACHE: what a fetch with cache: "no-store" sends.
inline constexpr int32_t kLoadDisableCache = 1 << 4;
// net::MEDIUM, a fetch's own: somebody waits for the answer. Edge's default for a
// load from no page, IDLE, lets everything else go first.
inline constexpr int32_t kRequestPriorityMedium = 4;
// network::mojom::RequestMode, CredentialsMode and RedirectMode. Another server
// need not say that the site may read it: nothing of the user's goes there. A
// redirect ends the load.
inline constexpr int32_t kRequestModeNoCors = 1;
inline constexpr int32_t kRequestModeCors = 2;
inline constexpr int32_t kCredentialsModeOmit = 0;
inline constexpr int32_t kCredentialsModeInclude = 2;
inline constexpr int32_t kRedirectModeError = 1;
// What Edge's logs name a request that has no traffic annotation of its own
// ("undefined").
inline constexpr int32_t kUndefinedTrafficAnnotation = 45578882;

// The header the page of a site is never shown either.
inline constexpr std::string_view kCookieHeader = "set-cookie";

// Whose cookies go along, and which of them: those of `origin`, as for a page of
// it that asks its own site, SameSite=Strict and Partitioned ones included.
inline void SetSite(void* request, std::string_view origin) {
  namespace rva = edge155::rva;
  namespace off = edge155::off;
  const OwnedGurl address(origin);
  // Each of these builds a field that owned nothing yet.
  using CreateFn = void*(__fastcall*)(void*, const void*);
  Callable<CreateFn>(rva::Origin_Create)(
      SubobjectAt(request, off::RESOURCE_REQUEST_request_initiator),
      address.Get());
  Field<bool>(request, off::RESOURCE_REQUEST_has_request_initiator) = true;

  const OwnedOrigin site(address);
  Callable<CreateFn>(rva::SiteForCookies_FromOrigin)(
      SubobjectAt(request, off::RESOURCE_REQUEST_site_for_cookies), site.Get());

  const void* trusted =
      SubobjectAt(request, off::RESOURCE_REQUEST_trusted_params);
  using CtorFn = void*(__fastcall*)(const void*);
  Callable<CtorFn>(rva::ResourceRequest_TrustedParams_ctor)(trusted);
  Field<bool>(request, off::RESOURCE_REQUEST_has_trusted_params) = true;
  const SameSiteIsolationInfo isolation(site);
  using AssignFn = void*(__fastcall*)(const void*, const void*);
  Callable<AssignFn>(rva::IsolationInfo_Assign)(trusted, isolation.Get());
}

// A network::ResourceRequest on Edge's heap, whose loader frees it.
[[nodiscard]] inline void* MakeRequest(const UrlLoadRequest& wanted) {
  namespace rva = edge155::rva;
  namespace off = edge155::off;
  void* request = EdgeNew(off::RESOURCE_REQUEST_size);
  using CtorFn = void*(__fastcall*)(void*);
  Callable<CtorFn>(rva::ResourceRequest_ctor)(request);
  FillEmptyStdString(SubobjectAt(request, off::RESOURCE_REQUEST_method),
                     wanted.method);
  using GurlFn = void*(__fastcall*)(void*, const std::string_view*);
  Callable<GurlFn>(rva::GURL_ctor_string)(
      SubobjectAt(request, off::RESOURCE_REQUEST_url), &wanted.address);
  SetSite(request, wanted.origin);
  using HeadersFn = void(__fastcall*)(void*, const std::string_view*);
  Callable<HeadersFn>(rva::HttpRequestHeaders_AddHeadersFromString)(
      SubobjectAt(request, off::RESOURCE_REQUEST_headers), &wanted.headers);
  Field<int32_t>(request, off::RESOURCE_REQUEST_load_flags) = kLoadDisableCache;
  Field<int32_t>(request, off::RESOURCE_REQUEST_priority) =
      kRequestPriorityMedium;
  Field<int32_t>(request, off::RESOURCE_REQUEST_mode) =
      wanted.hasCookies ? kRequestModeCors : kRequestModeNoCors;
  Field<int32_t>(request, off::RESOURCE_REQUEST_credentials_mode) =
      wanted.hasCookies ? kCredentialsModeInclude : kCredentialsModeOmit;
  Field<int32_t>(request, off::RESOURCE_REQUEST_redirect_mode) =
      kRedirectModeError;
  return request;
}

// The network::SharedURLLoaderFactory of a profile's default storage, its
// reference let go of at the end.
class LoaderFactory {
 public:
  explicit LoaderFactory(void* browserContext) {
    using FactoryFn = void**(__fastcall*)(const void*, void**);
    Callable<FactoryFn>(
        edge155::rva::
            StoragePartitionImpl_GetURLLoaderFactoryForBrowserProcess)(
        StorageOf(browserContext), &factory_);
  }
  ~LoaderFactory() {
    using AssignFn = void**(__fastcall*)(void**, void*);
    Callable<AssignFn>(edge155::rva::SharedURLLoaderFactoryRef_Assign)(
        &factory_, nullptr);
  }
  LoaderFactory(const LoaderFactory&) = delete;
  LoaderFactory& operator=(const LoaderFactory&) = delete;
  LoaderFactory(LoaderFactory&&) = delete;
  LoaderFactory& operator=(LoaderFactory&&) = delete;

  [[nodiscard]] void* Get() const {
    return factory_;
  }

 private:
  void* factory_ = nullptr;
};

// An empty std::string for Edge to fill, whose characters it puts on its heap.
class EdgeString {
 public:
  EdgeString() = default;
  ~EdgeString() {
    if (IsLongString(&string_)) {
      EdgeDelete(*PointerCast<void**>(&string_));
    }
  }
  EdgeString(const EdgeString&) = delete;
  EdgeString& operator=(const EdgeString&) = delete;
  EdgeString(EdgeString&&) = delete;
  EdgeString& operator=(EdgeString&&) = delete;

  [[nodiscard]] void* Get() {
    return &string_;
  }
  [[nodiscard]] std::string_view Text() const {
    return LibcxxStringCharacters<char>(&string_);
  }

 private:
  StdStringView string_;
};

[[nodiscard]] constexpr char LowerCase(char character) {
  const bool isUpperCase = character >= 'A' && character <= 'Z';
  return isUpperCase ? static_cast<char>(character - 'A' + 'a') : character;
}

// The lines of a net::HttpResponseHeaders as OnHead passes them on.
[[nodiscard]] inline std::string HeaderLines(const void* headers) {
  using LinesFn = bool(__fastcall*)(const void*, size_t*, void*, void*);
  const auto nextLine =
      Callable<LinesFn>(edge155::rva::HttpResponseHeaders_EnumerateHeaderLines);
  std::string lines;
  size_t iterator = 0;
  EdgeString name;
  EdgeString value;
  while (nextLine(headers, &iterator, name.Get(), value.Get())) {
    std::string lowerCaseName(name.Text());
    std::ranges::transform(lowerCaseName, lowerCaseName.begin(), LowerCase);
    const bool isCookie = lowerCaseName == kCookieHeader;
    if (!isCookie) {
      lines.append(lowerCaseName)
          .append(": ")
          .append(value.Text())
          .append("\n");
    }
  }
  return lines;
}

// Tells `listener` what a network::mojom::URLResponseHead says.
inline void TellHead(const void* head, UrlLoadListener& listener) {
  const auto* headers =
      Field<const void* const>(head, edge155::off::URL_RESPONSE_HEAD_headers);
  if (!headers) {
    listener.OnHead(0, {});
    return;
  }
  const int status = Field<int32_t>(
      headers, edge155::off::HTTP_RESPONSE_HEADERS_response_code);
  listener.OnHead(status, HeaderLines(headers));
}

inline void __fastcall InvokeWithHead(void* bindState, const void* /*address*/,
                                      void* head) {
  InvokeCallback(bindState, head);
}

// A base::OnceCallback<void(const GURL&, const URLResponseHead&)>: `body` gets
// the head, the second of the two.
[[nodiscard]] inline const void* MakeHeadCallback(CallbackBody body) {
  auto* callback = FromAddress<void*>(AddressOf(MakeCallback(std::move(body))));
  Field<void*>(callback, edge155::off::BIND_STATE_invoke) =
      PointerCast<void*>(InvokeWithHead);
  return callback;
}

// `closure` points at a base::OnceClosure that was moved to us: one BindState
// pointer.
inline void ReleaseClosure(void** closure) {
  using ReleaseFn = void(__fastcall*)(void**);
  Callable<ReleaseFn>(edge155::rva::CallbackHolder_Release)(closure);
}
inline void RunClosure(void** closure) {
  void* bindState = *closure;
  using InvokeFn = void(__fastcall*)(void*);
  Field<InvokeFn>(bindState, edge155::off::BIND_STATE_invoke)(bindState);
  ReleaseClosure(closure);
}

// network::SimpleURLLoaderStreamConsumer, for Edge to call: its vtable is these
// three, in this order, then a destructor that Edge never calls. What Edge passes
// by value and is no number, a std::string_view or a base::OnceClosure, arrives
// by address, a closure for us to free.
class StreamConsumer {
 public:
  StreamConsumer(const StreamConsumer&) = delete;
  StreamConsumer& operator=(const StreamConsumer&) = delete;
  StreamConsumer(StreamConsumer&&) = delete;
  StreamConsumer& operator=(StreamConsumer&&) = delete;

  virtual void OnDataReceived(const std::string_view* bytes, void** resume) = 0;
  virtual void OnComplete(bool isWhole) = 0;
  virtual void OnRetry(void** startRetry) = 0;

 protected:
  StreamConsumer() = default;
  ~StreamConsumer() = default;
};

struct LoaderDeleter {
  void operator()(void* loader) const {
    constexpr int32_t kFreesMemory = 1;
    using DeleteFn = void*(__fastcall*)(void*, int32_t);
    VirtualFunction<DeleteFn>(
        loader, edge155::off::SIMPLE_URL_LOADER_delete_slot)(loader,
                                                             kFreesMemory);
  }
};
// A network::SimpleURLLoader. Its end cancels the load, after which it calls
// nobody.
using OwnedLoader = std::unique_ptr<void, LoaderDeleter>;

[[nodiscard]] inline OwnedLoader MakeLoader(const UrlLoadRequest& wanted) {
  const void* request = MakeRequest(wanted);
  // base::Location: only names the caller in traces, and may name nobody.
  alignas(16) const uint8_t nowhere[edge155::off::Location_size] = {};
  void* loader = nullptr;
  using CreateFn =
      void**(__fastcall*)(void**, const void**, const int32_t*, const void*);
  Callable<CreateFn>(edge155::rva::SimpleURLLoader_Create)(
      &loader, &request, &kUndefinedTrafficAnnotation, nowhere);
  return OwnedLoader(loader);
}

class RunningLoad final : public StreamConsumer {
 public:
  RunningLoad(const UrlLoadRequest& wanted, UrlLoadListener& listener)
      : listener_(&listener), loader_(MakeLoader(wanted)) {
    namespace off = edge155::off;
    using AllowFn = void(__fastcall*)(void*, bool);
    Method<AllowFn>(off::SIMPLE_URL_LOADER_SetAllowHttpErrorResults_slot)(
        loader_.get(), true);
    const void* onHead = MakeHeadCallback([this](const void* head) {
      TellHead(head, *listener_);
    });
    using HeadFn = void(__fastcall*)(void*, const void**);
    Method<HeadFn>(off::SIMPLE_URL_LOADER_SetOnResponseStartedCallback_slot)(
        loader_.get(), &onHead);
    if (!wanted.body.empty()) {
      using AttachFn = void(__fastcall*)(void*, const std::string_view*);
      Method<AttachFn>(off::SIMPLE_URL_LOADER_AttachStringForUpload_slot)(
          loader_.get(), &wanted.body);
    }
    const LoaderFactory factory(wanted.browserContext);
    using StartFn = void(__fastcall*)(void*, void*, StreamConsumer*);
    Method<StartFn>(off::SIMPLE_URL_LOADER_DownloadAsStream_slot)(
        loader_.get(), factory.Get(), this);
  }
  ~RunningLoad() = default;
  // Edge holds its address.
  RunningLoad(const RunningLoad&) = delete;
  RunningLoad& operator=(const RunningLoad&) = delete;
  RunningLoad(RunningLoad&&) = delete;
  RunningLoad& operator=(RunningLoad&&) = delete;

  void OnDataReceived(const std::string_view* bytes, void** resume) override {
    listener_->OnBody(*bytes);
    RunClosure(resume);
  }
  void OnComplete(bool /*isWhole*/) override {
    using ErrorFn = int32_t(__fastcall*)(const void*);
    listener_->OnEnd(Method<ErrorFn>(
        edge155::off::SIMPLE_URL_LOADER_NetError_slot)(loader_.get()));
  }
  // Never called: no retry was asked for.
  void OnRetry(void** startRetry) override {
    ReleaseClosure(startRetry);
  }

 private:
  template <PointerType Function>
  [[nodiscard]] Function Method(uintptr_t slot) const {
    return VirtualFunction<Function>(loader_.get(), slot);
  }

  // First, so that it is counted until the loader is gone. The callback for the
  // head is counted too, but Edge frees that one as the body begins.
  HeldByEdge held_;
  UrlLoadListener* listener_;
  OwnedLoader loader_;
};

}  // namespace url_load

// Destroying it cancels the load: its listener hears nothing more.
class UrlLoad {
 public:
  void Start(const UrlLoadRequest& request, UrlLoadListener& listener) {
    running_ = std::make_unique<url_load::RunningLoad>(request, listener);
  }

 private:
  std::unique_ptr<url_load::RunningLoad> running_;
};

}  // namespace edgeplus::edge
