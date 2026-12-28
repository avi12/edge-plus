// speech_token_test.cpp — unit tests for the token that marks our utterances.
#include "voices/edge/reader/speech_token.h"

#include <array>
#include <cstdint>
#include <string>

#include "check.h"

namespace {

using edgeplus::test::Check;
using edgeplus::test::RunAll;
using edgeplus::voices::kTokenByteCount;
using edgeplus::voices::kTokenPrefix;
using edgeplus::voices::ProcessToken;
using edgeplus::voices::TokenFrom;

void TestTokenSpellsEveryByte() {
  constexpr std::array<uint8_t, 4> kBytes = {0x00, 0x0f, 0xa5, 0xff};
  const std::string token = TokenFrom(kBytes);
  Check(token == "x-edgeplus-000fa5ff", "each byte is two digits", token);
}

void TestProcessTokenIsKeptForTheProcess() {
  const std::string& token = ProcessToken();
  Check(token.starts_with(kTokenPrefix), "the token has its prefix", token);
  Check(token.size() == kTokenPrefix.size() + (2 * kTokenByteCount),
        "the token holds every random byte", token);
  Check(token.find_first_not_of("0123456789abcdef", kTokenPrefix.size()) ==
            std::string::npos,
        "only digits follow the prefix", token);
  Check(&ProcessToken() == &token, "the process has one token");
}

}  // namespace

int main() {
  return RunAll(
      {TestTokenSpellsEveryByte, TestProcessTokenIsKeptForTheProcess});
}
