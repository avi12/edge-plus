// find_regex.h — a regular expression's shape checked before a page runs it.
// Pure; tested in test/find/find_text_test.cpp.
#pragma once
#include <cstddef>
#include <string_view>
#include <vector>

namespace edgeplus::find_text {

inline constexpr size_t kMaxPatternChars = 500;
// --- the regular expression ----------------------------------------------------

enum class PatternProblem {
  kNone,
  kEmpty,  // nothing typed: not an error, just nothing to search
  kTooLong,
  kUnbalanced,  // a group or a character class that never closes (or closes twice)
  kDanglingEscape,  // a lone backslash at the end
  kNestedRepeat,    // a repeated group that repeats inside: can hang the page
};

[[nodiscard]] inline constexpr const char* ProblemText(
    PatternProblem problem) noexcept {
  switch (problem) {
    case PatternProblem::kNone:
    case PatternProblem::kEmpty:
      return "";
    case PatternProblem::kTooLong:
      return "That pattern is too long.";
    case PatternProblem::kUnbalanced:
      return "A bracket or parenthesis is not closed.";
    case PatternProblem::kDanglingEscape:
      return "The pattern ends with a lone backslash.";
    case PatternProblem::kNestedRepeat:
      return "That pattern repeats a repeat and could hang the page.";
  }
  return "";
}

[[nodiscard]] inline constexpr bool IsRepeatChar(char character) noexcept {
  return character == '*' || character == '+';
}

[[nodiscard]] inline constexpr bool StartsRepeat(char character) noexcept {
  return character == '*' || character == '+' || character == '{';
}

// Whether the group closed at `closing` is repeated though its body, ending in a
// repeat, repeats already.
[[nodiscard]] inline constexpr bool IsNestedRepeat(std::string_view pattern,
                                                   size_t closing,
                                                   bool isBodyRepeating) {
  const size_t next = closing + 1;
  return isBodyRepeating && next < pattern.size() &&
         StartsRepeat(pattern[next]);
}

// Check a regular expression's shape before a page runs it. The page's own
// RegExp has the last word on syntax; this refuses what it would only report
// after the page had already started (a group left open is reported by the
// page, but a nested repeat such as (a+)+ is accepted by it and then runs for
// minutes), and keeps the message in one place.
[[nodiscard]] inline PatternProblem CheckRegex(std::string_view pattern) {
  if (pattern.empty()) {
    return PatternProblem::kEmpty;
  }
  const bool isTooLong = pattern.size() > kMaxPatternChars;
  if (isTooLong) {
    return PatternProblem::kTooLong;
  }
  // For each open group: whether its body ended in a repeat.
  std::vector<bool> groupEndsInRepeat;
  bool isInClass = false;
  bool isPreviousRepeat = false;
  for (size_t i = 0; i < pattern.size(); i++) {
    const char character = pattern[i];
    const bool isEscape = character == '\\';
    if (isEscape) {
      const bool isLast = i + 1 == pattern.size();
      if (isLast) {
        return PatternProblem::kDanglingEscape;
      }
      i++;
      isPreviousRepeat = false;
    } else if (isInClass) {
      isInClass = character != ']';
      isPreviousRepeat = false;
    } else if (character == '[') {
      isInClass = true;
      isPreviousRepeat = false;
    } else if (character == '(') {
      groupEndsInRepeat.push_back(false);
      isPreviousRepeat = false;
    } else if (character == ')') {
      if (groupEndsInRepeat.empty()) {
        return PatternProblem::kUnbalanced;
      }
      const bool isBodyRepeating = groupEndsInRepeat.back();
      groupEndsInRepeat.pop_back();
      if (IsNestedRepeat(pattern, i, isBodyRepeating)) {
        return PatternProblem::kNestedRepeat;
      }
      isPreviousRepeat = false;
    } else {
      // A "?" right after a repeat only makes it lazy: it is still a repeat.
      const bool isLazyMark = character == '?' && isPreviousRepeat;
      isPreviousRepeat = IsRepeatChar(character) || isLazyMark;
    }
    if (!groupEndsInRepeat.empty()) {
      groupEndsInRepeat.back() = isPreviousRepeat;
    }
  }
  const bool isOpen = isInClass || !groupEndsInRepeat.empty();
  return isOpen ? PatternProblem::kUnbalanced : PatternProblem::kNone;
}

}  // namespace edgeplus::find_text
