// strings.h — the libc++ strings Edge's functions take and return: views over
// our characters, a std::u16string and a std::string read or built in place,
// and UTF-8 to and from UTF-16 (converted here, never by Edge).
#pragma once
#include <windows.h>
#include <algorithm>
#include <cstdint>
#include <cstring>
#include <memory>
#include <string_view>
#include <string>
#include "core/address.h"
#include "edge/api/binding.h"
#include "edge/api/memory.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

// A libc++ string (std::string or std::u16string, 24 bytes) is in its long
// form, its characters on the heap, when the top bit of its last byte is set.
inline bool IsLongString(const void* string) {
  return (static_cast<const uint8_t*>(
              string)[edge155::off::U16STRING_short_size] &
          edge155::off::U16STRING_long_flag) != 0;
}
// That bit in a long string's capacity word.
inline constexpr uint64_t kLongCapacityFlag =
    uint64_t{edge155::off::U16STRING_long_flag} << (8 * (sizeof(uint64_t) - 1));

// The characters of a libc++ string of `Character`s, inline or on the heap.
template <class Character>
inline std::basic_string_view<Character> LibcxxStringCharacters(
    const void* string) {
  const auto* bytes = static_cast<const uint8_t*>(string);
  if (IsLongString(string)) {
    return {
        *PointerCast<const Character* const*>(bytes),
        *PointerCast<const size_t*>(bytes + edge155::off::U16STRING_long_size)};
  }
  return {PointerCast<const Character*>(bytes),
          bytes[edge155::off::U16STRING_short_size]};
}

// A libc++ std::u16string keeps up to 11 characters inline (23 bytes and the
// terminator).
inline constexpr size_t kU16InlineCapacity = 11;
struct U16String {
  uint64_t _[3] = {};
};
static_assert(sizeof(U16String) == 24, "a libc++ std::u16string is 24 bytes");
// Fills `out` with `utf8` as a libc++ std::u16string, converted here rather
// than by Edge's base::UTF8ToUTF16: its copies are byte-identical wrappers over
// different directions (UTF8ToUTF16 and UTF16ToUTF8), so a port that matches by
// body can land on the wrong one, which turns every title into mojibake. A text
// of 11 characters or fewer sits inline, a longer one on Edge's heap so that
// FreeU16String (or Edge) can release it.
inline void Utf8ToUtf16(U16String* out, std::string_view utf8) {
  *out = U16String{};
  if (utf8.empty()) {
    return;
  }
  // Not null-terminated: the length goes with it.
  const char* const source = std::to_address(utf8.begin());
  const int sourceLength = static_cast<int>(utf8.size());
  const int length =
      MultiByteToWideChar(CP_UTF8, 0, source, sourceLength, nullptr, 0);
  const bool isUnconvertible = length <= 0;
  if (isUnconvertible) {
    return;
  }
  auto* bytes = PointerCast<uint8_t*>(out);
  const auto characterCount = static_cast<size_t>(length);
  const bool isInline = characterCount <= kU16InlineCapacity;
  if (isInline) {
    MultiByteToWideChar(CP_UTF8, 0, source, sourceLength,
                        PointerCast<wchar_t*>(bytes), length);
    bytes[edge155::off::U16STRING_short_size] = static_cast<uint8_t>(length);
    return;
  }
  const size_t capacity = characterCount + 1;
  auto* heap = static_cast<char16_t*>(EdgeNew(capacity * sizeof(char16_t)));
  MultiByteToWideChar(CP_UTF8, 0, source, sourceLength,
                      PointerCast<wchar_t*>(heap), length);
  heap[characterCount] = u'\0';
  const uint64_t capacityAndFlag = capacity | kLongCapacityFlag;
  std::memcpy(bytes, &heap, sizeof(heap));
  std::memcpy(bytes + edge155::off::U16STRING_long_size, &characterCount,
              sizeof(characterCount));
  std::memcpy(bytes + 2 * sizeof(uint64_t), &capacityAndFlag,
              sizeof(capacityAndFlag));
}

struct U16View {
  const char16_t* data = nullptr;
  uint64_t length = 0;
};
static_assert(sizeof(U16View) == 16, "a std::u16string_view is {data, size}");
inline U16View U16StringView(const void* string) {
  const std::u16string_view characters =
      LibcxxStringCharacters<char16_t>(string);
  return U16View{characters.data(), characters.size()};
}

// A libc++ string in its long form (pointer, size, capacity with the top bit
// set), over characters that outlive the call: enough for a callee that only
// reads or copies it.
template <class Character>
struct LongStringView {
  const Character* data = nullptr;
  uint64_t size = 0;
  uint64_t capacityAndFlag = 0;
};
using StdStringView = LongStringView<char>;
static_assert(sizeof(StdStringView) == 24, "a libc++ std::string is 24 bytes");

inline StdStringView MakeStdStringView(const std::string& text) {
  return StdStringView{text.c_str(), text.size(),
                       static_cast<uint64_t>(text.size()) | kLongCapacityFlag};
}

// A libc++ std::string's characters.
inline std::string StdStringText(const void* string) {
  return std::string(LibcxxStringCharacters<char>(string));
}

// A std::string keeps up to 22 characters inline (23 bytes and the terminator).
inline constexpr size_t kStdStringInlineCapacity = 22;

// Gives Edge's empty std::string at `string` a text that fits inline.
inline void FillEmptyStdString(void* string, std::string_view text) {
  const bool canFill =
      !IsLongString(string) && text.size() <= kStdStringInlineCapacity;
  if (!canFill) {
    return;
  }
  auto* bytes = static_cast<uint8_t*>(string);
  std::ranges::copy(text, bytes);
  bytes[text.size()] = 0;
  bytes[edge155::off::U16STRING_short_size] = static_cast<uint8_t>(text.size());
}

// Puts `prefix` in front of Edge's std::string at `string`. The characters move
// to a new block of Edge's own heap: Edge frees it with the size the capacity
// word names, so that is exactly what is allocated.
inline void PrependToStdString(void* string, std::string_view prefix) {
  const std::string_view current = LibcxxStringCharacters<char>(string);
  const size_t size = prefix.size() + current.size();
  const size_t capacity = size + 1;
  auto* characters = static_cast<char*>(EdgeNew(capacity));
  if (!characters) {
    return;
  }
  char* const afterPrefix = std::ranges::copy(prefix, characters).out;
  *std::ranges::copy(current, afterPrefix).out = '\0';
  if (IsLongString(string)) {
    EdgeDelete(*static_cast<void**>(string));
  }
  *static_cast<StdStringView*>(string) =
      StdStringView{characters, size, capacity | kLongCapacityFlag};
}

[[nodiscard]] inline std::wstring Utf8ToWide(std::string_view utf8) {
  if (utf8.empty()) {
    return std::wstring();
  }
  const char* const source = std::to_address(utf8.begin());
  const int sourceLength = static_cast<int>(utf8.size());
  const int length =
      MultiByteToWideChar(CP_UTF8, 0, source, sourceLength, nullptr, 0);
  std::wstring wide(static_cast<size_t>(length), L'\0');
  MultiByteToWideChar(CP_UTF8, 0, source, sourceLength, wide.data(), length);
  return wide;
}

inline std::string Utf16ToUtf8(U16View text) {
  const bool isEmptyText = text.length == 0;
  if (isEmptyText) {
    return std::string();
  }
  const int length = static_cast<int>(text.length);
  const int byteCount =
      WideCharToMultiByte(CP_UTF8, 0, PointerCast<const wchar_t*>(text.data),
                          length, nullptr, 0, nullptr, nullptr);
  std::string utf8(static_cast<size_t>(byteCount), '\0');
  WideCharToMultiByte(CP_UTF8, 0, PointerCast<const wchar_t*>(text.data),
                      length, utf8.data(), byteCount, nullptr, nullptr);
  return utf8;
}

// Free a u16string we made with Utf8ToUtf16 (its text is on Edge's heap when
// it outgrew the inline buffer).
inline void FreeU16String(U16String* string) {
  if (IsLongString(string)) {
    EdgeDelete(*PointerCast<void**>(string));
  }
}

// A u16string made from UTF-8 for a call into Edge, freed when it goes out of
// scope.
struct OwnedU16String {
  explicit OwnedU16String(std::string_view utf8) {
    Utf8ToUtf16(&text, utf8);
  }
  ~OwnedU16String() {
    FreeU16String(&text);
  }
  OwnedU16String(const OwnedU16String&) = delete;
  OwnedU16String& operator=(const OwnedU16String&) = delete;
  OwnedU16String(OwnedU16String&&) = delete;
  OwnedU16String& operator=(OwnedU16String&&) = delete;

  U16String text{};
};

}  // namespace edgeplus::edge
