// address.h — the one place that reinterprets bits: an address as a typed
// pointer and back, a pointer as another type of pointer, and a pointer through
// a Win32 message parameter. No other file writes a reinterpret_cast (the lint
// gate rejects one), so every unchecked conversion greps by these names.
#pragma once
#include <bit>
#include <cstdint>
#include <type_traits>

namespace edgeplus {

template <class Type>
concept PointerType = std::is_pointer_v<Type>;

// The object or function at `address`.
template <PointerType Pointer>
[[nodiscard]] inline Pointer FromAddress(uintptr_t address) noexcept {
  return std::bit_cast<Pointer>(address);
}

// Where an object or a function is.
template <class Pointee>
[[nodiscard]] inline uintptr_t AddressOf(Pointee* pointer) noexcept {
  return std::bit_cast<uintptr_t>(pointer);
}

template <PointerType Pointer, class Pointee>
inline constexpr bool kKeepsConst =
    !std::is_const_v<Pointee> ||
    std::is_const_v<std::remove_pointer_t<Pointer>>;

// `pointer` as another type of pointer; like reinterpret_cast, it cannot drop
// a const.
template <PointerType Pointer, class Pointee>
  requires kKeepsConst<Pointer, Pointee>
[[nodiscard]] inline Pointer PointerCast(Pointee* pointer) noexcept {
  return FromAddress<Pointer>(AddressOf(pointer));
}

// Win32 hands a callback its context, and a window its procedure, as a signed
// integer (LPARAM, LONG_PTR).
template <PointerType Pointer>
[[nodiscard]] inline Pointer FromParameter(intptr_t parameter) noexcept {
  return std::bit_cast<Pointer>(parameter);
}
template <class Pointee>
[[nodiscard]] inline intptr_t ToParameter(Pointee* pointer) noexcept {
  return std::bit_cast<intptr_t>(pointer);
}

}  // namespace edgeplus
