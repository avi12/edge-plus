// rva_network.h — asking a service through Edge's own network code, as the user's
// profile: an HTTP load, a WebSocket and one cookie (edge/api/network/).
#pragma once
#include <cstdint>

namespace edgeplus::edge155::rva {
// --- asking a service: the profile's storage and the site ---
// StoragePartition* BrowserContext::GetDefaultStoragePartition(this). UI thread.
inline constexpr uintptr_t BrowserContext_GetDefaultStoragePartition =
    0x1105840;
// url::Origin* url::Origin::Create(hidden return pointer, const GURL&), and the
// destructor (url::Origin's is the one of its SchemeHostPort).
inline constexpr uintptr_t Origin_Create = 0x1076cee;
inline constexpr uintptr_t Origin_dtor = 0x1076b36;
// net::IsolationInfo net::IsolationInfo::CreateForInternalRequest(hidden return
// pointer, const url::Origin& top frame): request type kOther, the only one the
// network service takes for a WebSocket, top frame and frame both the origin,
// and the site for cookies the origin's: a first-party request of the site.
inline constexpr uintptr_t IsolationInfo_CreateForInternalRequest = 0x103931f0;
inline constexpr uintptr_t IsolationInfo_dtor = 0x117c4d0;

// --- asking a service: one HTTP load ---
// scoped_refptr<network::SharedURLLoaderFactory> StoragePartitionImpl::
// GetURLLoaderFactoryForBrowserProcess(this): what Edge's own features load
// through, trusted to name the site a request is for. Returned through a hidden
// second parameter, with a reference taken.
inline constexpr uintptr_t
    StoragePartitionImpl_GetURLLoaderFactoryForBrowserProcess = 0x11ee320;
// scoped_refptr<SharedURLLoaderFactory>::operator=(this, SharedURLLoaderFactory*):
// with null it only lets go of what the pointer held.
inline constexpr uintptr_t SharedURLLoaderFactoryRef_Assign = 0xf97ca70;

// ResourceRequest::ResourceRequest(this): a GET without a site, an initiator or
// trusted parameters, whose fields own nothing yet.
inline constexpr uintptr_t ResourceRequest_ctor = 0xd240c8;
// ResourceRequest::TrustedParams::TrustedParams(this). Its isolation_info, a
// scoped_refptr, comes first.
inline constexpr uintptr_t ResourceRequest_TrustedParams_ctor = 0x26627bc;
// net::SiteForCookies SiteForCookies::FromOrigin(const url::Origin&).
inline constexpr uintptr_t SiteForCookies_FromOrigin = 0x24fc150;
// IsolationInfo& IsolationInfo::operator=(this, const IsolationInfo&).
inline constexpr uintptr_t IsolationInfo_Assign = 0x11995e0;
// void HttpRequestHeaders::AddHeadersFromString(this, std::string_view): "\r\n"
// between the lines.
inline constexpr uintptr_t HttpRequestHeaders_AddHeadersFromString = 0x11808c0;

// std::unique_ptr<SimpleURLLoader> SimpleURLLoader::Create(
// std::unique_ptr<ResourceRequest>, const NetworkTrafficAnnotationTag&,
// const base::Location&). The rest of a loader goes through its vtable
// (off::SIMPLE_URL_LOADER_*).
inline constexpr uintptr_t SimpleURLLoader_Create = 0x2662d04;
// bool HttpResponseHeaders::EnumerateHeaderLines(this, size_t* iterator,
// std::string* name, std::string* value).
inline constexpr uintptr_t HttpResponseHeaders_EnumerateHeaderLines = 0x19f2a40;

// --- asking a service: a WebSocket ---
// Edge has nine WebSocket clients of its own in the browser process
// (streaming_client::StreamingWebSocketClient 0xf01f1f4 is the plainest,
// edge::cloud_messaging::MojoWebSocketClient 0x10c732a4 the most general). Each
// is the same code around the calls below, and each drops something ours needs:
// the net error, the text frames, or an Origin that is not the wss address's.

// network::mojom::NetworkContext* StoragePartitionImpl::GetNetworkContext(this)
// (StoragePartition's slot 0x10): always a NetworkContextProxy, connected anew
// when the network process restarted. UI thread.
inline constexpr uintptr_t StoragePartitionImpl_GetNetworkContext = 0x11e9f00;
// void NetworkContextProxy::CreateWebSocket(this, url, requested protocols, ...):
// the parameters are CreateWebSocketFn's (web_socket_request.h). Those that own
// something arrive by address and are emptied here.
inline constexpr uintptr_t NetworkContextProxy_CreateWebSocket = 0xeb67af0;
// ClientSecurityState::ClientSecurityState(this): off::ClientSecurityState_size
// bytes of Edge's heap, which CreateWebSocket frees. The network service takes no
// null one: a bad message closes the profile's whole network context.
inline constexpr uintptr_t ClientSecurityState_ctor = 0x30052f4;
// const base::UnguessableToken& network::GetNoOpNetworkRestrictionsId().
inline constexpr uintptr_t Network_GetNoOpNetworkRestrictionsId = 0x26ecb44;

// --- asking a service: what a WebSocket answers on, two mojo interfaces ---
// mojo::internal::BindingStateBase: its ctor(this), Close(this) and dtor(this).
// A mojo::Receiver is one of these and its stub (off::BindingStateBase_size).
inline constexpr uintptr_t BindingStateBase_ctor = 0x10dcd4c;
inline constexpr uintptr_t BindingStateBase_Close = 0x5baf5e;
inline constexpr uintptr_t BindingStateBase_dtor = 0x10985b8;
// void BindingStateBase::BindNewPipe(this, PendingRemoteState* out, task runner,
// const char* interface, validator, bool passes associated kinds, span* sync
// methods, stub, version, message to method info, message to method name): as
// Receiver<WebSocketHandshakeClient>::BindNewPipeAndPassRemote, always inlined,
// calls it.
inline constexpr uintptr_t BindingStateBase_BindNewPipe = 0xd6753a;
// void BindingStateBase::set_connection_error_handler(this, OnceClosure*): takes
// the closure over.
inline constexpr uintptr_t BindingStateBase_set_connection_error_handler =
    0x11c0be6;
// The vftables of the stubs that call an implementation held by a raw pointer
// (WebSocketHandshakeClientStub / WebSocketClientStub<RawPtrImplRefTraits>).
inline constexpr uintptr_t WebSocketHandshakeClientStub_vftable = 0x120bede0;
inline constexpr uintptr_t WebSocketClientStub_vftable = 0x120bedc0;
// What BindNewPipe is given for the handshake: its validator and the two that
// name a message for traces (the last is folded with every other interface's).
inline constexpr uintptr_t WebSocketHandshakeClient_ValidateRequest = 0xeb7ee50;
inline constexpr uintptr_t WebSocketHandshakeClient_MessageToMethodInfo =
    0xeb7ea80;
inline constexpr uintptr_t WebSocketHandshakeClient_MessageToMethodName =
    0xe815610;
// void Receiver<WebSocketClient>::Bind(this, PendingReceiverState*): takes the
// pending receiver over.
inline constexpr uintptr_t WebSocketClientReceiver_Bind = 0xf01f528;
// void OnOpeningHandshakeStarted(client, WebSocketHandshakeRequestPtr*) of
// StreamingWebSocketClient, which only frees the request, as Edge's other
// clients do.
inline constexpr uintptr_t WebSocketHandshakeRequest_Free = 0xf01f3e0;
// WebSocketHandshakeResponse::~WebSocketHandshakeResponse(this).
inline constexpr uintptr_t WebSocketHandshakeResponse_dtor = 0xeb7e69a;

// --- asking a service: the open WebSocket ---
// void Remote<network::mojom::WebSocket>::Bind(this, PendingRemoteState*): takes
// the pending remote over. Remote::reset(this) (folded with every other remote's)
// closes it and leaves nothing to destroy.
inline constexpr uintptr_t WebSocketRemote_Bind = 0xf01f488;
inline constexpr uintptr_t MojoRemote_reset = 0xecb6a70;
// WebSocketProxy::SendMessage(this, type, uint64 length), whose bytes go into the
// writable pipe, StartReceiving(this) and StartClosingHandshake(this, uint16
// code, const std::string& reason).
inline constexpr uintptr_t WebSocketProxy_SendMessage = 0xeb7f250;
inline constexpr uintptr_t WebSocketProxy_StartReceiving = 0xeb7f300;
inline constexpr uintptr_t WebSocketProxy_StartClosingHandshake = 0xeb7f390;

// --- asking a service: a WebSocket's two data pipes ---
// MojoResult MojoReadData(handle, options, void* bytes, uint32* count) and
// MojoWriteData(handle, const void* bytes, uint32* count, options).
inline constexpr uintptr_t MojoReadData = 0x31b19d6;
inline constexpr uintptr_t MojoWriteData = 0x26fbfbc;
inline constexpr uintptr_t MojoClose = 0x51a183;
// std::unique_ptr<mojo::SimpleWatcher> make_unique(hidden return pointer, const
// base::Location&, const ArmingPolicy&), calling on the current sequence; its
// dtor (it is freed after); MojoResult Watch(this, handle, signals, condition,
// RepeatingCallback, by value); and ArmOrNotify(this).
inline constexpr uintptr_t SimpleWatcher_MakeUnique = 0x1530904;
inline constexpr uintptr_t SimpleWatcher_dtor = 0x10cd53c;
inline constexpr uintptr_t SimpleWatcher_Watch = 0x1ef675a;
inline constexpr uintptr_t SimpleWatcher_ArmOrNotify = 0x10ccb9e;

// --- asking a service: the one cookie of claude.ai ---
// A network::mojom::RestrictedCookieManager answers for one origin only and takes
// the name of the cookie: the network process drops the others before it answers
// (network::RestrictedCookieManager::CookieListToGetAllForUrlCallback, 0xe787c80).
// Edge itself does all of this in content::SignedExchangeHandler::
// CheckAbsenceOfCookies (0xf1e9f60). The CookieManager of the whole profile
// (StoragePartitionImpl::GetCookieManagerForBrowserProcess, 0x2e43e70) has no such
// choice: it would hand back every cookie of the address.
// The profile's partition, the origin, the net::IsolationInfo it takes and the end
// of its mojo::Remote are those of a socket.
//
// void content::StoragePartitionImpl::CreateRestrictedCookieManager(this,
// RestrictedCookieManagerRole, const url::Origin&, const net::IsolationInfo&,
// bool is_service_worker, int process_id, int routing_id, bool,
// CookieSettingOverrides, CookieSettingOverrides devtools (one byte each),
// PendingReceiver<RestrictedCookieManager>, PendingRemote<CookieAccessObserver>).
// It takes both pipe ends over; an empty observer is allowed.
inline constexpr uintptr_t StoragePartitionImpl_CreateRestrictedCookieManager =
    0x2c52cee;
// void mojo::internal::InterfacePtrState<RestrictedCookieManager>::BindNewPipe(
// this, PendingReceiver* other end, scoped_refptr<SequencedTaskRunner>): a
// mojo::Remote is this state and nothing else. Every interface has its own copy
// of this function, alike but for the proxy it makes.
inline constexpr uintptr_t RestrictedCookieManagerRemote_BindNewPipe =
    0xf1e7c90;
// void network::mojom::RestrictedCookieManagerProxy::GetAllForUrl(this, const
// GURL&, const net::SiteForCookies&, const url::Origin& top_frame_origin,
// net::StorageAccessApiStatus, CookieManagerGetOptionsPtr, bool is_ad_tagged,
// bool apply_devtools_overrides, bool force_disable_third_party_cookies,
// OnceCallback<void(const std::vector<net::CookieWithAccessResult>&)>). It takes
// the options and the callback over.
inline constexpr uintptr_t RestrictedCookieManagerProxy_GetAllForUrl =
    0xeb5bcf0;
// std::string net::CanonicalCookie::Value(this): Edge keeps the value encrypted
// in memory, so its field says nothing.
inline constexpr uintptr_t CanonicalCookie_Value = 0x263b800;
}  // namespace edgeplus::edge155::rva
