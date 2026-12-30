// secret_text.h — pure: a text that may have the token of an account in it. It
// is in one place in memory, and is wiped there once nobody needs it, as Rust's
// SecretBytes is.
#pragma once
#include <windows.h>
#include <string_view>
#include <utility>
#include <vector>

namespace edgeplus::voices::network {

class SecretText {
 public:
  SecretText() = default;
  explicit SecretText(std::string_view text)
      : characters_(text.begin(), text.end()) {
  }
  ~SecretText() {
    SecureZeroMemory(characters_.data(), characters_.size());
  }
  SecretText(const SecretText&) = delete;
  SecretText& operator=(const SecretText&) = delete;
  // A vector hands its memory over, where a std::string leaves a copy of a short
  // text behind.
  SecretText(SecretText&& other) noexcept = default;
  // The text that was here goes with the other one, which wipes it.
  SecretText& operator=(SecretText&& other) noexcept {
    std::swap(characters_, other.characters_);
    return *this;
  }

  // Lasts as long as this does.
  [[nodiscard]] std::string_view View() const {
    return {characters_.data(), characters_.size()};
  }

 private:
  std::vector<char> characters_;
};

}  // namespace edgeplus::voices::network
