// ask_scripts.h — the page scripts of a question: read the page's paragraphs as
// sentences, and highlight the ones named. Answers are parsed by ask_text.h.
#pragma once
#include <span>
#include <string>
#include "assistant/ask_text.h"
#include "assistant/ask_reply.h"
#include "find/text/web_text.h"
#include "find/search/find_scripts.h"

namespace edgeplus::find_scripts {

// The page's paragraphs, each split into sentences; every sentence is
// remembered as a live Range so the ones Copilot names can be marked later.
inline std::string ReadParagraphsScript() {
  std::string body = R"JS(
    if (document.contentType === )JS";
  body += web_text::JsStringLiteral(kPdfContentType);
  body += R"JS() {
      return )JS";
  body += web_text::JsErrorAnswer("PDF pages cannot be read yet.");
  body += R"JS(;
    }
    var map = fx.collect();
    fx.units = [];
    var texts = [];
    var total = 0;
    var isCut = false;
    for (var i = 0; i < map.groups.length; i++) {
      var group = map.groups[i];
      var from = map.starts[group.from];
      var to = map.starts[group.to] + map.lens[group.to];
      var raw = map.text.slice(from, to);
      var text = raw.trim();
      if (!text) {
        continue;
      }
      var textStart = from + raw.search(/\S/);
      if (total + text.length > )JS";
  body += std::to_string(kMaxReadChars);
  body += R"JS() {
        isCut = true;
        break;
      }
      total += text.length;
      var sentences = [];
      var pattern = /[^.!?]+(?:[.!?]+["')\]]*(?=\s|$)|$)/g;
      var match;
      while ((match = pattern.exec(text)) !== null) {
        var sentence = match[0].trim();
        var begin = textStart + match.index + match[0].search(/\S/);
        var range = sentence ? fx.rangeFor(map, begin, begin + sentence.length) : null;
        if (range) {
          fx.units.push(range);
          sentences.push(sentence.slice(0, )JS";
  body += std::to_string(kMaxParagraphCarryChars);
  body += R"JS());
        }
      }
      if (sentences.length) {
        texts.push(sentences.join()JS";
  body +=
      web_text::JsStringLiteral(std::string(1, ask_text::kSentenceSeparator));
  body += R"JS());
      }
    }
    return )JS";
  const std::string paragraphSeparator =
      web_text::JsStringLiteral(std::string(1, ask_text::kParagraphSeparator));
  body += web_text::JsOkAnswer({web_text::JsBoolField("isCut"),
                                "texts.join(" + paragraphSeparator + ")"});
  body += ";";
  return Wrap(body);
}

// `indices` are positions in the sentence list ReadParagraphsScript answered; a
// sentence whose text has left the page is skipped.
inline std::string HighlightParagraphsScript(std::span<const int> indices) {
  std::string body = RequireHighlights();
  body += R"JS(
    var wanted = [)JS";
  body += ask_text::IndexList(indices);
  body += R"JS(];
    var ranges = [];
    wanted.forEach(function (index) {
      var unit = fx.units[index];
      if (unit && !unit.collapsed) {
        ranges.push(unit.cloneRange());
      }
    });
    fx.show(ranges);
    var isCapped = false;
    var current = 0;
    if (ranges.length) {
      fx.goTo(0);
    }
    )JS";
  body += ShownAnswer();
  return Wrap(body);
}

}  // namespace edgeplus::find_scripts
