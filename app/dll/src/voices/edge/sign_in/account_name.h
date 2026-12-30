// account_name.h — pure: what the user calls the account whose voices a service's
// are, and what is said as its sign-in ends.
#pragma once
#include <cstdint>
#include <string>
#include <string_view>
#include "voices/edge/engine/speech_engine.g.h"

namespace edgeplus::voices {

[[nodiscard]] constexpr std::string_view AccountNameOf(Service service) {
  switch (service) {
    case Service::kGoogle:
      return "Google";
    case Service::kClaude:
      return "Claude";
    case Service::kChatgpt:
      return "ChatGPT";
  }
  return "";
}

// Where the user can sign in again.
enum class SignInPlace : uint8_t {
  // A window of the account's profile is open, and the notice's button leads to
  // the sign-in page there.
  kOpenWindow,
  // Only InPrivate windows are open, whose own sign-in would be another one.
  kNormalWindow
};

// The first sentence matters most: a narrow window cuts the end.
[[nodiscard]] inline std::string SignInNoticeText(Service service,
                                                  SignInPlace place) {
  std::string text = "Your ";
  text += AccountNameOf(service);
  text += " sign-in has expired. ";
  text += place == SignInPlace::kOpenWindow
              ? "A Microsoft voice reads on."
              : "Sign in again in a normal window.";
  return text;
}

// The other button only closes the notice.
[[nodiscard]] constexpr std::string_view SignInNoticeButton(SignInPlace place) {
  return place == SignInPlace::kOpenWindow ? "Connect" : "OK";
}

}  // namespace edgeplus::voices
