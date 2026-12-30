// web_socket_request.h — asking a profile's network context for a WebSocket, as
// the page of a site asks it for one of its own. The network service does the
// handshake, with the profile's cookies for the site; it never hands them over.
#pragma once
#include <array>
#include <cstdint>
#include <string_view>
#include "edge/api/binding.h"
#include "edge/api/memory.h"
#include "edge/api/network/mojo_objects.h"
#include "edge/api/network/site_request.h"
#include "edge/api/page/navigation.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

struct WebSocketRequest {
  // The regular profile's content::BrowserContext.
  void* browserContext = nullptr;
  std::string_view address;  // wss
  // "https://claude.ai": what the Origin header says, and the site the cookies
  // are first-party on.
  std::string_view origin;
};

// network::mojom::IPAddressSpace.
enum class AddressSpace : int32_t {
  kUnknown = 3
};

// NetworkContext::CreateWebSocket. What it takes over is a pointer to not const.
using CreateWebSocketFn = void(__fastcall*)(
    void* networkContext, const void* url, const void* requestedProtocols,
    StorageAccessStatus, const void* isolationInfo, void* additionalHeaders,
    const void* originatingProcess, const void* origin,
    const void** clientSecurityState, uint32_t options,
    const int32_t* annotation, PendingMojoPipe* handshakeClient,
    PendingMojoPipe* networkObserver, PendingMojoPipe* authenticationHandler,
    PendingMojoPipe* headerClient, const void* throttlingProfile,
    const void* networkRestrictions, AddressSpace requestedSpace,
    const void* targetNetwork);

// Sends the request; the answer comes on `handshakeClient`, which is taken over.
inline void CreateWebSocketFor(void* networkContext, const OwnedGurl& address,
                               const OwnedOrigin& origin,
                               PendingMojoPipe* handshakeClient) {
  const SameSiteIsolationInfo isolationInfo(origin);
  using StateFn = void*(__fastcall*)(void*);
  const void* clientSecurityState =
      Callable<StateFn>(edge155::rva::ClientSecurityState_ctor)(
          EdgeNew(edge155::off::ClientSecurityState_size));
  // An empty std::vector, an empty std::optional of up to 16 bytes, and
  // network::OriginatingProcessId of the browser itself.
  const std::array<uint64_t, 3> none{};
  std::array<uint64_t, 3> noHeaders{};
  PendingMojoPipe noObserver;
  PendingMojoPipe noAuthenticationHandler;
  PendingMojoPipe noHeaderClient;
  // Nothing blocked: the profile's own cookie settings decide.
  constexpr uint32_t kNoOptions = 0;
  // net::NetworkTrafficAnnotationTag: the one of a page's WebSocket
  // (WebSocketConnectorImpl).
  constexpr int32_t kPageWebSocketAnnotation = 0x1064840;
  using RestrictionsFn = const void*(__fastcall*)();
  const void* networkRestrictions = Callable<RestrictionsFn>(
      edge155::rva::Network_GetNoOpNetworkRestrictionsId)();
  Callable<CreateWebSocketFn>(
      edge155::rva::NetworkContextProxy_CreateWebSocket)(
      networkContext, address.Get(), none.data(), StorageAccessStatus::kNone,
      isolationInfo.Get(), noHeaders.data(), none.data(), origin.Get(),
      &clientSecurityState, kNoOptions, &kPageWebSocketAnnotation,
      handshakeClient, &noObserver, &noAuthenticationHandler, &noHeaderClient,
      none.data(), networkRestrictions, AddressSpace::kUnknown, none.data());
}

// Binds `receiver` to one end of a new pipe and returns the other, to hand on:
// Receiver<WebSocketHandshakeClient>::BindNewPipeAndPassRemote.
[[nodiscard]] inline PendingMojoPipe BindHandshakeClient(
    MojoReceiver& receiver) {
  PendingMojoPipe remote;
  // Edge keeps the name with the receiver, no longer.
  constexpr const char* kInterface = "network.mojom.WebSocketHandshakeClient";
  const void* currentSequence = nullptr;
  constexpr bool kPassesAssociatedKinds = false;
  const std::array<uint64_t, 2> noSyncMethods{};
  constexpr uint32_t kVersion = 0;
  using BindFn = void(__fastcall*)(void*, PendingMojoPipe*, const void*,
                                   const char*, void*, bool, const void*, void*,
                                   uint32_t, void*, void*);
  Callable<BindFn>(edge155::rva::BindingStateBase_BindNewPipe)(
      receiver.Get(), &remote, currentSequence, kInterface,
      At(edge155::rva::WebSocketHandshakeClient_ValidateRequest),
      kPassesAssociatedKinds, noSyncMethods.data(), receiver.Stub(), kVersion,
      At(edge155::rva::WebSocketHandshakeClient_MessageToMethodInfo),
      At(edge155::rva::WebSocketHandshakeClient_MessageToMethodName));
  return remote;
}

// Whether the network service takes `url` for a WebSocket. It must be asked
// first: for one it does not take, it closes the profile's network context.
[[nodiscard]] inline bool IsSecureWebSocketUrl(std::string_view address,
                                               const OwnedGurl& url) {
  return address.starts_with("wss://") &&
         Field<bool>(url.Get(), edge155::off::GURL_is_valid);
}

// Sends `request` for the profile it names, `handshakeReceiver` getting the
// answer. False: it was not sent, and none will come.
[[nodiscard]] inline bool SendWebSocketRequest(
    const WebSocketRequest& request, MojoReceiver& handshakeReceiver) {
  const OwnedGurl address(request.address);
  const bool canBeSent = request.browserContext != nullptr &&
                         IsSecureWebSocketUrl(request.address, address);
  if (!canBeSent) {
    return false;
  }
  const void* storage = StorageOf(request.browserContext);
  if (!storage) {
    return false;
  }
  using ContextFn = void*(__fastcall*)(const void*);
  void* networkContext = Callable<ContextFn>(
      edge155::rva::StoragePartitionImpl_GetNetworkContext)(storage);
  if (!networkContext) {
    return false;
  }
  PendingMojoPipe handshakeClient = BindHandshakeClient(handshakeReceiver);
  CreateWebSocketFor(networkContext, address,
                     OwnedOrigin(OwnedGurl(request.origin)), &handshakeClient);
  return true;
}

}  // namespace edgeplus::edge
