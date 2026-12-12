// strings.h — the libc++ strings Edge's functions take and return: views over
// our characters, a std::u16string and a std::string read or built in place,
// and UTF-8 to UTF-16 through Edge's own conversion.
#pragma once
#include <cstdint>
#include <cstring>
#include <string_view>
#include <string>
#include "edge/api/binding.h"
#include "edge/api/memory.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

struct U8View {
  const char* data = nullptr;
  uint64_t len = 0;
};
static_assert(sizeof(U8View) == 16, "a std::string_view is {data, size}");
// A libc++ std::u16string keeps up to 11 characters inline (23 bytes and the
// terminator).
inline constexpr size_t kU16InlineCapacity = 11;
struct U16String {
  uint64_t _[3] = {};
};
static_assert(sizeof(U16String) == 24, "a libc++ std::u16string is 24 bytes");
// Fills `out` with `view` as a libc++ std::u16string, converted here rather
// than by Edge's base::UTF8ToUTF16: its copies are byte-identical wrappers over
// different directions (UTF8ToUTF16 and UTF16ToUTF8), so a port that matches by
// body can land on the wrong one, which turns every title into mojibake. A text
// of 11 characters or fewer sits inline, a longer one on Edge's heap so that
// FreeU16String (or Edge) can release it.
inline void Utf8ToUtf16(U16String* out, const U8View* view) {
  *out = U16String{};
  const bool isEmptyText = view->len == 0;
  if (isEmptyText) {
    return;
  }
  const int sourceLength = static_cast<int>(view->len);
  const int length =
      MultiByteToWideChar(CP_UTF8, 0, view->data, sourceLength, nullptr, 0);
  if (length <= 0) {
    return;
  }
  auto* bytes = reinterpret_cast<uint8_t*>(out);
  const auto characterCount = static_cast<size_t>(length);
  const bool isInline = characterCount <= kU16InlineCapacity;
  if (isInline) {
    MultiByteToWideChar(CP_UTF8, 0, view->data, sourceLength,
                        reinterpret_cast<wchar_t*>(bytes), length);
    bytes[edge155::off::U16STRING_short_size] = static_cast<uint8_t>(length);
    return;
  }
  const size_t capacity = characterCount + 1;
  auto* heap = static_cast<char16_t*>(EdgeNew(capacity * sizeof(char16_t)));
  MultiByteToWideChar(CP_UTF8, 0, view->data, sourceLength,
                      reinterpret_cast<wchar_t*>(heap), length);
  heap[characterCount] = u'\0';
  const uint64_t flag = uint64_t{edge155::off::U16STRING_long_flag}
                        << (8 * (sizeof(uint64_t) - 1));
  const uint64_t capacityAndFlag = capacity | flag;
  std::memcpy(bytes, &heap, sizeof(heap));
  std::memcpy(bytes + edge155::off::U16STRING_long_size, &characterCount,
              sizeof(characterCount));
  std::memcpy(bytes + 2 * sizeof(uint64_t), &capacityAndFlag,
              sizeof(capacityAndFlag));
}
inline void Utf8ToUtf16(U16String* out, const char* utf8) {
  const U8View view{utf8, strlen(utf8)};
  Utf8ToUtf16(out, &view);
}

struct U16View {
  const char16_t* data = nullptr;
  uint64_t length = 0;
};
static_assert(sizeof(U16View) == 16, "a std::u16string_view is {data, size}");
inline U16View U16StringView(const void* string) {
  const auto* bytes = static_cast<const uint8_t*>(string);
  const bool isLong = (bytes[edge155::off::U16STRING_short_size] &
                       edge155::off::U16STRING_long_flag) != 0;
  if (isLong) {
    return U16View{*reinterpret_cast<const char16_t* const*>(bytes),
                   *reinterpret_cast<const size_t*>(
                       bytes + edge155::off::U16STRING_long_size)};
  }
  return U16View{reinterpret_cast<const char16_t*>(bytes),
                 bytes[edge155::off::U16STRING_short_size]};
}

// A libc++ std::string in its long form (pointer, size, capacity with the top
// bit set), over characters that outlive the call: enough for a callee that only
// reads or copies it.
struct StdStringView {
  const char* data = nullptr;
  uint64_t size = 0;
  uint64_t capacityAndFlag = 0;
};
static_assert(sizeof(StdStringView) == 24, "a libc++ std::string is 24 bytes");

inline StdStringView MakeStdStringView(const std::string& text) {
  constexpr uint64_t kLongFlag = uint64_t{1} << 63;
  return StdStringView{text.c_str(), text.size(),
                       static_cast<uint64_t>(text.size()) | kLongFlag};
}

// A libc++ std::string's characters (the same layout as the u16string above).
inline std::string StdStringText(const void* string) {
  const auto* bytes = static_cast<const uint8_t*>(string);
  const bool isLong = (bytes[edge155::off::U16STRING_short_size] &
                       edge155::off::U16STRING_long_flag) != 0;
  if (isLong) {
    return std::string(*reinterpret_cast<const char* const*>(bytes),
                       *reinterpret_cast<const size_t*>(
                           bytes + edge155::off::U16STRING_long_size));
  }
  return std::string(reinterpret_cast<const char*>(bytes),
                     bytes[edge155::off::U16STRING_short_size]);
}

inline std::string Utf16ToUtf8(U16View text) {
  const bool isEmptyText = text.length == 0;
  if (isEmptyText) {
    return std::string();
  }
  const int length = static_cast<int>(text.length);
  const int byteCount = WideCharToMultiByte(
      CP_UTF8, 0, reinterpret_cast<const wchar_t*>(text.data), length, nullptr,
      0, nullptr, nullptr);
  std::string utf8(static_cast<size_t>(byteCount), '\0');
  WideCharToMultiByte(CP_UTF8, 0, reinterpret_cast<const wchar_t*>(text.data),
                      length, utf8.data(), byteCount, nullptr, nullptr);
  return utf8;
}

// Free a u16string we made with Utf8ToUtf16 (its text is on Edge's heap when
// it outgrew the inline buffer).
inline void FreeU16String(U16String* string) {
  auto* bytes = reinterpret_cast<uint8_t*>(string);
  const bool isLong = (bytes[edge155::off::U16STRING_short_size] &
                       edge155::off::U16STRING_long_flag) != 0;
  if (isLong) {
    EdgeDelete(*reinterpret_cast<void**>(bytes));
  }
}

// A u16string made from UTF-8 for a call into Edge, freed when it goes out of
// scope.
struct OwnedU16String {
  explicit OwnedU16String(std::string_view utf8) {
    const U8View view{utf8.data(), utf8.size()};
    Utf8ToUtf16(&text, &view);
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
