// ask_reply.h — Copilot's reply to a question read into the sentences to
// highlight. Pure; tested in test/assistant/ask_text_test.cpp. Copilot only
// names sentences by label, checked against the labels sent, so a reply can
// never highlight something that was not offered.
#pragma once
#include <cctype>
#include <cstddef>
#include <span>
#include <string>
#include <string_view>
#include <vector>
#include "find/text/web_text.h"
#include "assistant/ask_text.h"

namespace edgeplus::ask_text {

// --- Copilot's reply ---------------------------------------------------------------------

struct Reply {
  bool isOk = false;
  std::string text;
  std::string error;
};

// The Copilot script answers `ok US reply text` or `err US message`.
[[nodiscard]] inline Reply ParseReply(std::string_view raw) {
  Reply reply;
  const size_t separator = raw.find(web_text::kFieldSeparator);
  const std::string_view marker = raw.substr(0, separator);
  const std::string_view rest = separator == std::string_view::npos
                                    ? std::string_view()
                                    : raw.substr(separator + 1);
  const bool isOkReply = marker == web_text::kOkTag;
  if (isOkReply) {
    reply.isOk = true;
    reply.text = rest;
  } else if (marker == web_text::kErrorTag) {
    reply.error = rest;
  } else {
    reply.error = "The chat page gave an answer Edge could not read.";
  }
  return reply;
}

struct Answer {
  std::vector<int> indices;  // the offered sentences it named, in its order
  bool isNone = false;       // it said no sentence answers
  std::string note;          // its sentence on what it found
};

[[nodiscard]] inline bool IsWordChar(char character) {
  return std::isalnum(static_cast<unsigned char>(character)) != 0;
}

// The number of a label such as "P12" at `start`, or -1. `end` is where the
// label stops.
[[nodiscard]] inline int LabelAt(std::string_view text, size_t start,
                                 size_t* end) {
  const bool isP =
      start < text.size() && (text[start] == 'P' || text[start] == 'p');
  const bool isWordStart = start == 0 || !IsWordChar(text[start - 1]);
  const bool isNotLabelStart = !isP || !isWordStart;
  if (isNotLabelStart) {
    return -1;
  }
  size_t cursor = start + 1;
  int number = 0;
  constexpr size_t kMaxDigits = 6;
  while (cursor < text.size() && cursor - start - 1 < kMaxDigits &&
         std::isdigit(static_cast<unsigned char>(text[cursor]))) {
    number = number * 10 + (text[cursor] - '0');
    cursor++;
  }
  const bool hasDigits = cursor > start + 1;
  const bool isWordEnd = cursor >= text.size() || !IsWordChar(text[cursor]);
  const bool isNotLabel = !hasDigits || !isWordEnd;
  if (isNotLabel) {
    return -1;
  }
  *end = cursor;
  return number;
}

[[nodiscard]] inline constexpr bool Contains(std::span<const int> numbers,
                                             int number) noexcept {
  for (const int candidate : numbers) {
    const bool isMatch = candidate == number;
    if (isMatch) {
      return true;
    }
  }
  return false;
}

[[nodiscard]] inline constexpr bool IsLabelPunctuation(
    char character) noexcept {
  return std::string_view("[]().,;:-* \t").find(character) !=
         std::string_view::npos;
}

// Capped because the reply may run on into the page's own chrome (it is read
// from the page's text when its markup is not known).
inline constexpr size_t kMaxNoteChars = 200;

[[nodiscard]] inline std::string FirstSentence(std::string_view text) {
  size_t end = text.find('\n');
  const bool isLastLine = end == std::string_view::npos;
  if (isLastLine) {
    end = text.size();
  }
  for (size_t i = 0; i + 1 < end; i++) {
    const bool isStop = text[i] == '.' || text[i] == '!' || text[i] == '?';
    const bool isSentenceEnd = isStop && text[i + 1] == ' ';
    if (isSentenceEnd) {
      end = i + 1;
      break;
    }
  }
  std::string sentence = Trim(text.substr(0, end));
  const bool isLongNote = sentence.size() > kMaxNoteChars;
  if (isLongNote) {
    sentence = web_text::TruncateUtf8(sentence, kMaxNoteChars) + "...";
  }
  return sentence;
}

// The reply's first sentence after its leading labels.
[[nodiscard]] inline std::string NoteOf(std::string_view reply) {
  const std::string text = Trim(reply);
  size_t cursor = 0;
  while (cursor < text.size()) {
    size_t labelEnd = 0;
    if (IsLabelPunctuation(text[cursor])) {
      cursor++;
    } else if (LabelAt(text, cursor, &labelEnd) >= 0) {
      cursor = labelEnd;
    } else {
      break;
    }
  }
  return FirstSentence(Trim(text.substr(cursor)));
}

// The label that closes a run such as "P3-P5" (a hyphen or dash between two
// labels), or -1 when the label at `end` is not the start of one.
[[nodiscard]] inline int RunEndAt(std::string_view text, size_t end,
                                  size_t* runEnd) {
  size_t cursor = end;
  while (cursor < text.size() && text[cursor] == ' ') {
    cursor++;
  }
  const std::string_view dashes[] = {"-", "\xE2\x80\x93", "\xE2\x80\x94"};
  size_t dashLength = 0;
  for (const std::string_view dash : dashes) {
    const bool isDash = text.substr(cursor, dash.size()) == dash;
    if (isDash) {
      dashLength = dash.size();
    }
  }
  const bool hasNoDash = dashLength == 0;
  if (hasNoDash) {
    return -1;
  }
  cursor += dashLength;
  while (cursor < text.size() && text[cursor] == ' ') {
    cursor++;
  }
  return LabelAt(text, cursor, runEnd);
}

// A label it invented, or from another prompt, is ignored. A run P3-P5 names
// every offered sentence from 3 to 5.
[[nodiscard]] inline Answer ParseAnswer(std::string_view reply,
                                        const std::vector<int>& offered) {
  Answer answer;
  const auto add = [&](int number) {
    const bool isNew =
        Contains(offered, number) && !Contains(answer.indices, number);
    const bool shouldAdd = isNew && answer.indices.size() <
                                        static_cast<size_t>(kMaxLabelsPerReply);
    if (shouldAdd) {
      answer.indices.push_back(number);
    }
  };
  for (size_t i = 0; i < reply.size(); i++) {
    size_t end = 0;
    const int number = LabelAt(reply, i, &end);
    const bool isNegative = number < 0;
    if (isNegative) {
      continue;
    }
    i = end - 1;
    size_t runEnd = 0;
    const int last = RunEndAt(reply, end, &runEnd);
    const bool isRun = last > number;
    if (!isRun) {
      add(number);
      continue;
    }
    for (int iMember = number; iMember <= last; iMember++) {
      add(iMember);
    }
    i = runEnd - 1;
  }
  const std::string head = Trim(reply).substr(0, sizeof(kNoneWord) - 1);
  bool isHeadNone = head.size() == sizeof(kNoneWord) - 1;
  for (size_t i = 0; isHeadNone && i < head.size(); i++) {
    isHeadNone =
        std::toupper(static_cast<unsigned char>(head[i])) == kNoneWord[i];
  }
  answer.isNone = answer.indices.empty() && isHeadNone;
  answer.note = NoteOf(reply);
  return answer;
}

inline void Accumulate(std::vector<int>* highlights, const Answer& answer) {
  for (const int index : answer.indices) {
    const bool canAdd =
        highlights->size() < kMaxHighlights && !Contains(*highlights, index);
    if (canAdd) {
      highlights->push_back(index);
    }
  }
}

// The bar steps through them top to bottom, whatever order Copilot ranked them.
inline void SortAscending(std::vector<int>* indices) {
  for (size_t i = 1; i < indices->size(); i++) {
    for (size_t j = i; j > 0 && (*indices)[j - 1] > (*indices)[j]; j--) {
      const int swapped = (*indices)[j];
      (*indices)[j] = (*indices)[j - 1];
      (*indices)[j - 1] = swapped;
    }
  }
}

// "3,7,12"
[[nodiscard]] inline std::string IndexList(std::span<const int> indices) {
  std::string list;
  for (size_t i = 0; i < indices.size(); i++) {
    list += (i == 0 ? "" : ",") + std::to_string(indices[i]);
  }
  return list;
}

}  // namespace edgeplus::ask_text
