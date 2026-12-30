// network_bridge.h — what Rust asks of the services' sites (claude.ai,
// chatgpt.com, gemini.google.com) is carried out by Edge's own network code, on
// its UI thread, and what comes back is handed on. It knows nothing of what is
// asked. Any thread asks; a message-only window does the rest.
//
// The order at the end: Close on the UI thread, which ends everything that is
// under way, then the end of whoever asks and listens, then the destructor, on
// any thread.
#pragma once
#include <windows.h>
#include <exception>
#include <memory>
#include <string>
#include <utility>
#include "core/address.h"
#include "core/this_module.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/network/edge_network.h"
#include "voices/edge/network/exchanges.h"
#include "voices/edge/network/network_source.h"

namespace edgeplus::voices::network {

// Called on Edge's UI thread. It has to return soon and must neither throw nor
// wait for another thread.
using EventListener = void (*)(void* context, const NetworkEvent* event);

// Closed at first: OpenSite lets what is asked of a site through.
class NetworkBridge {
 public:
  // On the UI thread, where `listener` is called too. Without a window to be had
  // (HasWindow) it carries out nothing.
  NetworkBridge(EventListener listener, void* context)
      : exchanges_(std::make_unique<EdgeExchanges>(
            EdgeNetwork(),
            [listener, context](const NetworkEvent& event) {
              listener(context, &event);
            },
            [this] {
              PostMessageW(window_, kAdvanceMessage, 0, 0);
            })) {
    WNDCLASSEXW windowClass{sizeof(windowClass)};
    windowClass.lpfnWndProc = WindowProcedure;
    windowClass.hInstance = ThisModule();
    windowClass.lpszClassName = kClassName;
    RegisterClassExW(&windowClass);  // fails harmlessly if already registered
    window_ =
        CreateWindowExW(0, kClassName, nullptr, 0, 0, 0, 0, 0, HWND_MESSAGE,
                        nullptr, windowClass.hInstance, nullptr);
    if (window_) {
      SetWindowLongPtrW(window_, GWLP_USERDATA, ToParameter(exchanges_.get()));
    }
  }

  // Not closed when the window is still there. Only its own thread can destroy
  // it, so it loses its procedure, which is about to be unmapped; and only that
  // thread can take back what Edge has of the exchanges, so they are left.
  ~NetworkBridge() {
    if (window_) {
      SetWindowLongPtrW(window_, GWLP_WNDPROC, ToParameter(DefWindowProcW));
      exchanges_->Abandon();
      [[maybe_unused]] const EdgeExchanges* left = exchanges_.release();
    }
  }
  NetworkBridge(const NetworkBridge&) = delete;
  NetworkBridge& operator=(const NetworkBridge&) = delete;
  NetworkBridge(NetworkBridge&&) = delete;
  NetworkBridge& operator=(NetworkBridge&&) = delete;

  // On the UI thread.
  [[nodiscard]] bool HasWindow() const {
    return window_ != nullptr;
  }

  // What Rust is given. Good, from any thread, until this is destroyed.
  [[nodiscard]] const NetworkCalls& Calls() const {
    return calls_;
  }

  // On the UI thread: a voice that needs the site is in use.
  void OpenSite(Site site) {
    exchanges_->OpenSite(site);
  }

  // On the UI thread, at the switch-off of a site's voices: what is under way
  // with it ends, and whoever still asks is refused until it is opened again. The
  // other sites go on.
  void RetireSite(Site site) {
    exchanges_->RetireSite(site);
  }

  // On the UI thread, before the profile goes.
  void EndProfile(ProfileId profile) {
    exchanges_->EndProfile(profile);
  }

  // On the UI thread, before unload: RetireSite for all, and nothing is taken any
  // more. The class would keep pointing into the freed DLL.
  void Close() {
    // First: from here on nobody posts to the window.
    exchanges_->Close();
    HWND window = std::exchange(window_, nullptr);
    if (window) {
      DestroyWindow(window);
      UnregisterClassW(kClassName, ThisModule());
    }
  }

 private:
  using EdgeExchanges = Exchanges<EdgeNetwork>;

  static constexpr wchar_t kClassName[] = L"EdgePlusNetwork";
  static constexpr UINT kAdvanceMessage = WM_APP;

  [[nodiscard]] static EdgeExchanges& From(void* context) {
    return *static_cast<EdgeExchanges*>(context);
  }

  // Runs `ask`, which may find no memory for what it copies.
  template <class Ask>
  [[nodiscard]] static bool HasAsked(Ask ask) noexcept {
    try {
      return ask();
    } catch (const std::exception&) {
      return false;
    }
  }

  static bool Load(void* context, const HttpRequestView* request) noexcept {
    return HasAsked([context, request] {
      return From(context).Ask(
          {.id = request->id,
           .site = request->site,
           .profile = request->profile,
           .what = HttpLoad{
               .method = request->method,
               .cookies = request->cookies,
               .address = {request->address, request->addressLength},
               .headers =
                   SecretText({request->headers, request->headersLength}),
               .body = SecretText({request->body, request->bodyLength})}});
    });
  }

  static bool Connect(void* context,
                      const SocketRequestView* request) noexcept {
    return HasAsked([context, request] {
      return From(context).Ask(
          {.id = request->id,
           .site = request->site,
           .profile = request->profile,
           .what =
               Socket{.address = {request->address, request->addressLength}}});
    });
  }

  static bool SendText(void* context, ExchangeId socket, const char* text,
                       size_t length) noexcept {
    return HasAsked([context, socket, text, length] {
      return From(context).SendText(socket, {text, length});
    });
  }

  static bool AskLastOrganization(void* context, ProfileId profile,
                                  ExchangeId id) noexcept {
    return HasAsked([context, profile, id] {
      // Only claude.ai has it.
      return From(context).Ask({.id = id,
                                .site = Site::kClaude,
                                .profile = profile,
                                .what = LastOrganization{}});
    });
  }

  static void Cancel(void* context, ExchangeId id) noexcept {
    From(context).Cancel(id);
  }

  static LRESULT CALLBACK WindowProcedure(HWND window, UINT message,
                                          WPARAM wparam, LPARAM lparam) {
    const bool isDue = message == kAdvanceMessage;
    if (!isDue) {
      return DefWindowProcW(window, message, wparam, lparam);
    }
    FromParameter<EdgeExchanges*>(GetWindowLongPtrW(window, GWLP_USERDATA))
        ->Advance();
    return 0;
  }

  std::unique_ptr<EdgeExchanges> exchanges_;
  NetworkCalls calls_{.context = exchanges_.get(),
                      .load = &Load,
                      .connect = &Connect,
                      .sendText = &SendText,
                      .askLastOrganization = &AskLastOrganization,
                      .cancel = &Cancel};
  // Null once closed. Read under the exchanges' lock (their wake) or on the UI
  // thread, which changes it only once nothing wakes any more.
  HWND window_ = nullptr;
};

}  // namespace edgeplus::voices::network
