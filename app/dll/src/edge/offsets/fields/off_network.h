// off_network.h — struct field offsets and sizes: what a request through Edge's
// network code is made of, and what answers it (edge/api/network/).
#pragma once
#include <cstddef>
#include <cstdint>

namespace edgeplus::edge155::off {
// --- a WebSocket and the mojo objects around it ---
// GURL: whether it is one (bool).
inline constexpr uintptr_t GURL_is_valid = 0x18;
// url::Origin.
inline constexpr size_t Origin_size = 0x50;
// net::IsolationInfo: one counted pointer.
inline constexpr size_t IsolationInfo_size = 0x8;
// network::mojom::ClientSecurityState, as its make_unique allocates it.
inline constexpr size_t ClientSecurityState_size = 0xb0;
// mojo::internal::BindingStateBase; a Receiver's stub (vftable, implementation)
// comes right after it.
inline constexpr size_t BindingStateBase_size = 0x20;
// mojo::Remote: InterfacePtrStateBase, then the proxy the calls are made on. All
// zero is an unbound one.
inline constexpr size_t MojoRemote_size = 0x20;
inline constexpr uintptr_t MOJOREMOTE_proxy = 0x18;
// PendingRemote and PendingReceiver: the pipe's handle (null: none) and, in the
// first, the interface's version.
inline constexpr size_t MojoPendingState_size = 0x10;

// --- an HTTP load ---
// Read from ResourceRequest's constructor, move assignment and mojo serializer,
// and from SimpleURLLoaderImpl.
// network::ResourceRequest.
inline constexpr size_t RESOURCE_REQUEST_size = 0x7a0;
inline constexpr uintptr_t RESOURCE_REQUEST_method = 0x0;  // std::string
inline constexpr uintptr_t RESOURCE_REQUEST_url = 0x18;    // GURL
inline constexpr uintptr_t RESOURCE_REQUEST_site_for_cookies = 0x90;
// std::optional<url::Origin> and its engaged byte.
inline constexpr uintptr_t RESOURCE_REQUEST_request_initiator = 0xf0;
inline constexpr uintptr_t RESOURCE_REQUEST_has_request_initiator = 0x140;
inline constexpr uintptr_t RESOURCE_REQUEST_headers = 0x290;
inline constexpr uintptr_t RESOURCE_REQUEST_load_flags = 0x2c0;  // int32
inline constexpr uintptr_t RESOURCE_REQUEST_priority = 0x2c8;    // int32
inline constexpr uintptr_t RESOURCE_REQUEST_mode = 0x2d8;        // int32
// int32: SavesCookies compares it with kInclude (2).
inline constexpr uintptr_t RESOURCE_REQUEST_credentials_mode = 0x2e0;
inline constexpr uintptr_t RESOURCE_REQUEST_redirect_mode = 0x2e4;  // int32
// std::optional<TrustedParams> and its engaged byte.
inline constexpr uintptr_t RESOURCE_REQUEST_trusted_params = 0x418;
inline constexpr uintptr_t RESOURCE_REQUEST_has_trusted_params = 0x540;

// network::SimpleURLLoader's vtable.
inline constexpr uintptr_t SIMPLE_URL_LOADER_delete_slot = 0x0;
inline constexpr uintptr_t SIMPLE_URL_LOADER_DownloadAsStream_slot = 0x20;
inline constexpr uintptr_t SIMPLE_URL_LOADER_SetOnResponseStartedCallback_slot =
    0x40;
inline constexpr uintptr_t SIMPLE_URL_LOADER_SetAllowHttpErrorResults_slot =
    0x60;
// The overload that takes only the text, by std::string_view, and copies it.
inline constexpr uintptr_t SIMPLE_URL_LOADER_AttachStringForUpload_slot = 0x90;
inline constexpr uintptr_t SIMPLE_URL_LOADER_NetError_slot = 0xc8;

// network::mojom::URLResponseHead: its scoped_refptr<net::HttpResponseHeaders>,
// and there the status.
inline constexpr uintptr_t URL_RESPONSE_HEAD_headers = 0x18;
inline constexpr uintptr_t HTTP_RESPONSE_HEADERS_response_code = 0x38;

// --- the one cookie ---
// The contents a net::IsolationInfo points at: their net::SiteForCookies.
inline constexpr uintptr_t ISOLATIONINFO_CONTENTS_site_for_cookies = 0xc0;
// mojo::PendingReceiver<T>: all zero is an empty one. A PendingRemote is 8 bytes
// shorter (MojoPendingState_size).
inline constexpr size_t PendingReceiver_size = 0x18;
// mojo::InlinedStructPtr<network::mojom::CookieManagerGetOptions>: a std::string,
// how a cookie's name must match it, and whether there are options at all.
inline constexpr size_t CookieManagerGetOptionsPtr_size = 0x28;
inline constexpr uintptr_t COOKIEGETOPTIONS_name = 0x0;
inline constexpr uintptr_t COOKIEGETOPTIONS_match_type = 0x18;  // int32
inline constexpr uintptr_t COOKIEGETOPTIONS_state = 0x20;       // int32
inline constexpr int32_t COOKIEGETOPTIONS_match_equals = 0;  // 1: starts with
inline constexpr int32_t COOKIEGETOPTIONS_state_set = 1;
// network::mojom::RestrictedCookieManagerRole: NETWORK also sees a cookie that is
// hidden from the page's scripts (HttpOnly), which SCRIPT (0) does not.
inline constexpr int32_t RESTRICTEDCOOKIEMANAGER_role_network = 1;
// The process and the frame of a request that belongs to no page.
inline constexpr int32_t RESTRICTEDCOOKIEMANAGER_no_process = -1;
inline constexpr int32_t RESTRICTEDCOOKIEMANAGER_no_frame = -2;
// std::vector<net::CookieWithAccessResult> {data, size, capacity}; the
// net::CanonicalCookie comes first in each.
inline constexpr uintptr_t COOKIEVECTOR_data = 0x0;
inline constexpr uintptr_t COOKIEVECTOR_size = 0x8;
inline constexpr size_t CookieWithAccessResult_size = 0x160;
// std::string: net::CookieBase's name.
inline constexpr uintptr_t COOKIE_name = 0x8;
}  // namespace edgeplus::edge155::off
