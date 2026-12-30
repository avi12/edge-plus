// organization_id.h — whether a text is an organization's id of claude.ai: a
// uuid, 8-4-4-4-12 hexadecimal digits. Pure logic.
#pragma once
#include <algorithm>
#include <array>
#include <cstddef>
#include <string_view>

namespace edgeplus::edge {

inline constexpr size_t kUuidLength = 36;
inline constexpr std::array<size_t, 4> kUuidDashes{8, 13, 18, 23};

[[nodiscard]] constexpr bool IsHexadecimalDigit(char character) {
  return (character >= '0' && character <= '9') ||
         (character >= 'a' && character <= 'f') ||
         (character >= 'A' && character <= 'F');
}

[[nodiscard]] constexpr bool IsOrganizationId(std::string_view text) {
  const bool hasUuidLength = text.size() == kUuidLength;
  if (!hasUuidLength) {
    return false;
  }
  for (size_t i = 0; i < text.size(); i++) {
    const bool isDashPlace =
        std::ranges::find(kUuidDashes, i) != kUuidDashes.end();
    const bool isExpected =
        isDashPlace ? text[i] == '-' : IsHexadecimalDigit(text[i]);
    if (!isExpected) {
      return false;
    }
  }
  return true;
}

}  // namespace edgeplus::edge
