// ask_text.h — the text side of "Ask" in the find bar: the page's sentences and
// the prompts that carry them to Copilot (its reply is read by ask_reply.h).
// Pure; tested in test/assistant/ask_text_test.cpp.
#pragma once
#include <cctype>
#include <cstddef>
#include <string>
#include <string_view>
#include <vector>
#include "find/text/web_text.h"

namespace edgeplus::ask_text {

// Paragraphs cross from the page script as one string, between these; the
// sentences of one paragraph are between the second.
inline constexpr char kParagraphSeparator = '\x1e';
inline constexpr char kSentenceSeparator = '\x1d';

// A paragraph shorter than this is a label or a menu entry, not an answer.
inline constexpr size_t kMinParagraphChars = 12;
// What one paragraph may cost in a prompt; its later sentences are left out and
// a longer sentence is cut.
inline constexpr size_t kMaxParagraphChars = 600;
inline constexpr size_t kChunkChars = 6000;
inline constexpr size_t kMaxQuestionChars = 300;
inline constexpr size_t kMaxChunks = 4;
// A question about a whole list (the features, the steps) names every item.
inline constexpr size_t kMaxHighlights = 60;
inline constexpr int kMaxLabelsPerReply = 60;

inline constexpr char kNoneWord[] = "NONE";

// --- the page's sentences ------------------------------------------------------------

struct Sentence {
  int index = 0;  // its place in the page script's list: what gets highlighted
  int paragraph = 0;
  std::string text;
};

struct PageParagraphs {
  bool isOk = false;
  std::string error;
  bool isCut = false;              // the page held more text than was read
  std::vector<std::string> texts;  // every sentence of the page, in order
  std::vector<int> paragraphs;     // the paragraph each of them belongs to
};

// The page script answers `ok US isCut(0|1) US paragraph RS paragraph ...` or
// `err US message`, a paragraph being its trimmed sentences between GS.
[[nodiscard]] inline PageParagraphs ParsePageParagraphs(std::string_view raw) {
  PageParagraphs page;
  const std::vector<std::string> fields = web_text::SplitFields(raw);
  const bool isError = fields[0] == web_text::kErrorTag;
  if (isError) {
    page.error = fields.size() > 1 ? fields[1] : std::string();
    return page;
  }
  constexpr size_t kOkFieldCount = 3;
  const bool isComplete =
      fields[0] == web_text::kOkTag && fields.size() == kOkFieldCount;
  if (!isComplete) {
    page.error = web_text::kUnreadableAnswer;
    return page;
  }
  page.isOk = true;
  page.isCut = web_text::IsTrueField(fields[1]);
  const std::string& joined = fields[2];
  if (joined.empty()) {
    return page;
  }
  const std::vector<std::string> paragraphs =
      web_text::Split(joined, kParagraphSeparator);
  for (size_t iParagraph = 0; iParagraph < paragraphs.size(); iParagraph++) {
    for (const std::string& sentence :
         web_text::Split(paragraphs[iParagraph], kSentenceSeparator)) {
      page.texts.push_back(sentence);
      page.paragraphs.push_back(static_cast<int>(iParagraph));
    }
  }
  return page;
}

[[nodiscard]] inline std::string Trim(std::string_view text) {
  size_t start = 0;
  size_t end = text.size();
  while (start < end && std::isspace(static_cast<unsigned char>(text[start]))) {
    start++;
  }
  while (end > start &&
         std::isspace(static_cast<unsigned char>(text[end - 1]))) {
    end--;
  }
  return std::string(text.substr(start, end - start));
}

// So a label and its text stay on one line of the prompt.
[[nodiscard]] inline std::string Flatten(std::string_view text) {
  std::string flat;
  bool isPendingSpace = false;
  for (const char character : text) {
    if (std::isspace(static_cast<unsigned char>(character))) {
      isPendingSpace = !flat.empty();
    } else {
      if (isPendingSpace) {
        flat.push_back(' ');
      }
      isPendingSpace = false;
      flat.push_back(character);
    }
  }
  return flat;
}

// `paragraphs` says which paragraph each text belongs to; without it every text
// is a paragraph of its own.
[[nodiscard]] inline int ParagraphOf(const std::vector<int>& paragraphs,
                                     size_t index) {
  return index < paragraphs.size() ? paragraphs[index]
                                   : static_cast<int>(index);
}

inline void AppendParagraph(const std::vector<std::string>& texts, size_t first,
                            size_t last, int paragraph,
                            std::vector<Sentence>* kept) {
  std::vector<std::string> flats;
  size_t paragraphChars = 0;
  for (size_t i = first; i < last; i++) {
    flats.push_back(Flatten(texts[i]));
    paragraphChars += flats.back().size();
  }
  const bool isShortParagraph = paragraphChars < kMinParagraphChars;
  if (isShortParagraph) {
    return;
  }
  size_t keptChars = 0;
  for (size_t i = first; i < last && keptChars < kMaxParagraphChars; i++) {
    std::string& flat = flats[i - first];
    if (flat.empty()) {
      continue;
    }
    const bool isTooLong = flat.size() > kMaxParagraphChars;
    if (isTooLong) {
      flat = web_text::TruncateUtf8(flat, kMaxParagraphChars) + "...";
    }
    keptChars += flat.size();
    kept->push_back(Sentence{static_cast<int>(i), paragraph, flat});
  }
}

[[nodiscard]] inline std::vector<Sentence> Prepare(
    const std::vector<std::string>& texts,
    const std::vector<int>& paragraphs = {}) {
  std::vector<Sentence> kept;
  size_t first = 0;
  while (first < texts.size()) {
    const int paragraph = ParagraphOf(paragraphs, first);
    size_t last = first + 1;
    while (last < texts.size() && ParagraphOf(paragraphs, last) == paragraph) {
      last++;
    }
    AppendParagraph(texts, first, last, paragraph, &kept);
    first = last;
  }
  return kept;
}

// --- the prompts -------------------------------------------------------------------------

// In square brackets so it still stands out when Copilot's message box drops
// the line breaks between paragraphs, as it does with plain text.
[[nodiscard]] inline std::string LabelOf(int index) {
  return "[P" + std::to_string(index) + "]";
}

struct Chunk {
  std::vector<int> indices;
  std::string prompt;
};

struct Plan {
  std::vector<Chunk> chunks;
  bool isCut = false;  // paragraphs were left out: more than kMaxChunks fit
};

[[nodiscard]] inline std::string PromptHead(std::string_view question) {
  return "I am searching a web page. Below is text from it, one paragraph per "
         "line, each sentence starting with its label in square brackets.\n"
         "Question: \"" +
         std::string(question) +
         "\"\nReply with the labels of every sentence that is part of the "
         "answer, separated by commas, like: P3, P7. A question about a whole "
         "list (the features, the steps, the prices) needs every item of it. "
         "Name just the sentences that belong to the answer, not unrelated "
         "ones beside them; they may be in different paragraphs, and a run of "
         "neighbouring sentences can be written P3-P9. Use at most " +
         std::to_string(kMaxLabelsPerReply) +
         " labels (a run counts each of its sentences). If no sentence "
         "answers it, reply " +
         kNoneWord +
         ". After the labels, add one short sentence on what you found.\n\n";
}

[[nodiscard]] inline Plan PlanQuestion(std::string_view typedQuestion,
                                       const std::vector<Sentence>& sentences) {
  const std::string question =
      Flatten(web_text::TruncateUtf8(typedQuestion, kMaxQuestionChars));
  const std::string head = PromptHead(question);
  Plan plan;
  Chunk current;
  current.prompt = head;
  int previousParagraph = -1;
  for (const Sentence& sentence : sentences) {
    const std::string labelled = LabelOf(sentence.index) + " " + sentence.text;
    const bool isChunkFull =
        !current.indices.empty() &&
        current.prompt.size() - head.size() + labelled.size() + 1 > kChunkChars;
    if (isChunkFull) {
      plan.chunks.push_back(current);
      current = Chunk{};
      current.prompt = head;
      previousParagraph = -1;
      const bool isFull = plan.chunks.size() == kMaxChunks;
      if (isFull) {
        plan.isCut = true;
        return plan;
      }
    }
    const bool isSameParagraph = sentence.paragraph == previousParagraph;
    if (isSameParagraph) {
      current.prompt.back() = ' ';
    }
    previousParagraph = sentence.paragraph;
    current.indices.push_back(sentence.index);
    current.prompt += labelled + "\n";
  }
  if (!current.indices.empty()) {
    plan.chunks.push_back(current);
  }
  return plan;
}

}  // namespace edgeplus::ask_text
