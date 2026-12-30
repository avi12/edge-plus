// Unit test for voices/edge/sign_in/account_name.h: pure logic, no Edge.
#include <string>
#include "check.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/sign_in/account_name.h"

using edgeplus::test::Check;
using edgeplus::test::RunAll;
using edgeplus::voices::Service;
using edgeplus::voices::SignInNoticeButton;
using edgeplus::voices::SignInNoticeText;
using edgeplus::voices::SignInPlace;

namespace {

void TestSaysWhoseSignInEnded() {
  const std::string text =
      SignInNoticeText(Service::kChatgpt, SignInPlace::kOpenWindow);
  Check(text == "Your ChatGPT sign-in has expired. A Microsoft voice reads on.",
        "the account's own name", text);
}

// The button could lead nowhere with only InPrivate windows open.
void TestOffersNoSignInWithoutItsWindow() {
  const std::string text =
      SignInNoticeText(Service::kClaude, SignInPlace::kNormalWindow);
  Check(
      text ==
          "Your Claude sign-in has expired. Sign in again in a normal window.",
      "where the user can sign in", text);
  Check(SignInNoticeButton(SignInPlace::kNormalWindow) == "OK" &&
            SignInNoticeButton(SignInPlace::kOpenWindow) == "Connect",
        "only a button that leads there says so");
}

}  // namespace

int main() {
  return RunAll({TestSaysWhoseSignInEnded, TestOffersNoSignInWithoutItsWindow});
}
