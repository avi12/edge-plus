// speech_token.h — the secret mark a Google voice's utterance carries from Read
// Aloud's script to the controller. A web page can set any language on its own
// utterances but never sees this one, so it can't have a text sent to Google.
#pragma once
#include <windows.h>
#include <bcrypt.h>
#include <array>
#include <cstddef>
#include <cstdint>
#include <span>
#include <string>
#include <string_view>
#include "core/log.h"

#pragma comment(lib, "bcrypt.lib")

namespace edgeplus::voices {

inline constexpr std::string_view kTokenPrefix = "x-edgeplus-";
inline constexpr size_t kTokenByteCount = 16;

// Pure: `randomBytes` in lower case hexadecimal, behind the prefix.
[[nodiscard]] inline std::string TokenFrom(
    std::span<const uint8_t> randomBytes) {
  constexpr std::string_view kDigits = "0123456789abcdef";
  constexpr unsigned kHighDigitShift = 4;
  constexpr uint8_t kLowDigitMask = 0x0f;
  std::string token(kTokenPrefix);
  for (const uint8_t byte : randomBytes) {
    token += kDigits[byte >> kHighDigitShift];
    token += kDigits[byte & kLowDigitMask];
  }
  return token;
}

// This process's token, made at the first call; empty when Windows has no
// random numbers to give, and then no voice is offered. Never destroyed: a
// global with a destructor would run during DLL teardown, in no certain order.
[[nodiscard]] inline const std::string& ProcessToken() {
  static const auto& token = *new std::string([] {
    std::array<uint8_t, kTokenByteCount> randomBytes{};
    const NTSTATUS status = BCryptGenRandom(
        nullptr, randomBytes.data(), static_cast<ULONG>(randomBytes.size()),
        BCRYPT_USE_SYSTEM_PREFERRED_RNG);
    if (!BCRYPT_SUCCESS(status)) {
      Log("[voices] no random numbers for the token");
      return std::string();
    }
    return TokenFrom(randomBytes);
  }());
  return token;
}

}  // namespace edgeplus::voices
