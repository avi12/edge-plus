// Unit tests for reader_script.h: the text of the scripts and the mark. What
// the scripts do in Edge's reader needs an Edge.
#include <algorithm>
#include <iterator>
#include <set>
#include <sstream>
#include <string>
#include <string_view>
#include <vector>
#include "check.h"
#include "voices/edge/reader/reader_script.h"

namespace edgeplus::voices {

using test::Check;

namespace {

constexpr std::string_view kToken = "x-edgeplus-7f3a91c2";
// What Rust writes of a service's voices (split-core's voice_lists).
constexpr std::string_view kGoogleTable =
    R"([{"service":"Google","name":"Koda","id":"google-koda"}])";
constexpr std::string_view kChatgptTable =
    R"([{"service":"OpenAI","name":"Sol","id":"chatgpt-orbit"}])";
constexpr std::string_view kOtherToken = "x-edgeplus-00000000";

std::vector<std::string> Tables() {
  return {std::string(kGoogleTable), std::string(kChatgptTable)};
}

bool IsPrintableAscii(std::string_view text) {
  constexpr char kFirstPrintable = ' ';
  constexpr char kLastPrintable = '~';
  return std::ranges::all_of(text, [](char character) {
    return character == '\n' ||
           (character >= kFirstPrintable && character <= kLastPrintable);
  });
}

size_t CountOf(std::string_view text, std::string_view wanted) {
  size_t count = 0;
  size_t position = text.find(wanted);
  while (position != std::string_view::npos) {
    count++;
    position = text.find(wanted, position + wanted.size());
  }
  return count;
}

void CheckScriptText() {
  const std::string prelude = ReaderPrelude(kToken, Tables(), {});
  for (const std::string& script :
       {prelude, ReaderSleepScript(), ReaderRemoveScript()}) {
    Check(IsPrintableAscii(script), "a script is plain ASCII", script);
    Check(script.ends_with(";\n"), "a script ends as a statement", script);
  }
  // Edge's script follows on a line of its own, and must not turn strict.
  Check(prelude.starts_with("(() => {\n\"use strict\";\n"),
        "only the prelude's own function is strict", prelude);
  Check(ReaderPrelude(kToken, Tables(), {}) == prelude,
        "the same token, the same prelude");
}

void CheckEveryScriptNamesTheSameState() {
  const std::string name =
      web_text::JsStringLiteral(reader_prelude::kStateName);
  Check(CountOf(ReaderPrelude(kToken, Tables(), {}), name) == 1,
        "the prelude names its state once");
  Check(ReaderSleepScript() == "Object.getOwnPropertyDescriptor(globalThis, " +
                                   name + ")?.value.sleep();\n",
        "the sleep script", ReaderSleepScript());
  Check(ReaderRemoveScript() == "Object.getOwnPropertyDescriptor(globalThis, " +
                                    name + ")?.value.remove();\n",
        "the remove script", ReaderRemoveScript());
}

// Whichever service it is of, a table comes as Rust wrote it.
void CheckTablesInPrelude() {
  const std::string prelude = ReaderPrelude(kToken, Tables(), {});
  std::string expected = "const offered = [\n  ...";
  expected += kGoogleTable;
  expected += ",\n  ...";
  expected += kChatgptTable;
  expected += ",\n];\n";
  Check(prelude.find(expected) != std::string::npos,
        "every table is spread into the one list", prelude);
  const std::vector<std::string> noVoices = {"[]"};
  Check(ReaderPrelude(kToken, noVoices, {})
                .find("const offered = [\n  ...[],\n];\n") != std::string::npos,
        "a service none of whose voices are known adds none");
}

std::set<std::string> NamesIn(std::string_view text) {
  std::istringstream words{std::string(text)};
  return {std::istream_iterator<std::string>(words), {}};
}

void CheckVoiceNames() {
  const std::string_view script = reader_prelude::kVoiceNames;
  const size_t split = script.find("const men");
  Check(split != std::string_view::npos, "women's names, then men's");
  const std::set<std::string> women = NamesIn(script.substr(0, split));
  const std::set<std::string> men = NamesIn(script.substr(split));
  // The last two are Hila and Avri, as Edge writes them in Hebrew.
  for (const char* name :
       {"Sonia", "Ava", "Zira", "\\u05d4\\u05d9\\u05dc\\u05d4"}) {
    Check(women.contains(name) && !men.contains(name), "a woman's name", name);
  }
  for (const char* name :
       {"Ryan", "Andrew", "David", "\\u05d0\\u05d1\\u05e8\\u05d9"}) {
    Check(men.contains(name) && !women.contains(name), "a man's name", name);
  }
  for (const char* child : {"Ana", "Maisie", "Eloise"}) {
    Check(!women.contains(child) && !men.contains(child),
          "a child's voice never stands in", child);
  }
}

void CheckTokenInPrelude() {
  const std::string prelude = ReaderPrelude(kToken, Tables(), {});
  Check(CountOf(prelude, kToken) == 1, "the token is written once");
  Check(prelude.find("const mark = \"x-edgeplus-7f3a91c2-\";\n") !=
            std::string::npos,
        "the token is the start of the mark");
  Check(ReaderPrelude("a\"b\\c", Tables(), {})
                .find("const mark = \"a\\\"b\\\\c-\";\n") != std::string::npos,
        "a token can't leave its literal");
}

// The id is the service's own word: also one that no list of ours has is handed
// on, and Rust decides whether it can be a voice's.
void CheckVoiceMarked() {
  for (const Service service : kServices) {
    const std::string start =
        LanguageMark(kToken) + std::string(MarkPrefixOf(service));
    for (const std::string id : {"orbit", "E22", "a-voice_of-tomorrow"}) {
      const std::string lang = start + id;
      const std::optional<ChosenVoice> chosen = MarkedVoice(lang, kToken);
      Check(chosen.has_value() && chosen->service == service &&
                chosen->voice == id,
            "a marked lang names the service and its own id", lang);
      Check(!MarkedVoice(lang, kOtherToken).has_value(),
            "another token's mark is not ours", lang);
    }
    Check(!MarkedVoice(start, kToken).has_value(), "no id, no voice", start);
  }
  Check(!MarkedVoice(LanguageMark(kToken) + "orbit", kToken).has_value(),
        "an id without its service's prefix names nobody");
}

void CheckLanguagesOfOthers() {
  const std::string mark = LanguageMark(kToken);
  for (const std::string& lang :
       {std::string(), std::string("en-US"), std::string("nova"),
        std::string("-nova"), std::string(kToken), mark, mark + "nova",
        " " + mark + "google-nova", std::string(kToken) + "google-nova",
        std::string(kToken) + "_google-nova"}) {
    Check(!MarkedVoice(lang, kToken).has_value(), "not one of ours", lang);
  }
  Check(!MarkedVoice("-google-nova", "").has_value(), "no token, no voice");
}

// An InPrivate window's pick is marked as such; only accounts need it.
void CheckPrivatePick() {
  const std::string mark = LanguageMark(kToken);
  const std::string tag(kPrivatePickTag);
  const auto plain = MarkedVoice(mark + "claude-buttery", kToken);
  const auto picked = MarkedVoice(mark + tag + "claude-buttery", kToken);
  const auto chatgpt = MarkedVoice(mark + tag + "chatgpt-orbit", kToken);
  Check(plain.has_value() && !plain->isPrivatePick,
        "a carried-over pick has no private mark");
  Check(picked.has_value() && picked->isPrivatePick &&
            picked->service == Service::kClaude && plain.has_value() &&
            picked->voice == plain->voice,
        "a private pick names the same voice");
  Check(chatgpt.has_value() && chatgpt->isPrivatePick &&
            chatgpt->service == Service::kChatgpt && chatgpt->voice == "orbit",
        "the tag is gone before ChatGPT's id is read");
  Check(!MarkedVoice(tag + "claude-buttery", kToken).has_value() &&
            !MarkedVoice(mark + tag + tag + "claude-buttery", kToken),
        "the tag only counts right behind the mark, once");
  Check(!UsesAccount(Service::kGoogle) && UsesAccount(Service::kClaude) &&
            UsesAccount(Service::kChatgpt),
        "Google needs no account");
  Check(SiteOf(Service::kGoogle) == Site::kGemini &&
            !SpeechSiteOf(Service::kGoogle).has_value(),
        "Google's site is asked for its voices, never for speech");
  Check(SpeechSiteOf(Service::kClaude) == Site::kClaude &&
            SpeechSiteOf(Service::kChatgpt) == Site::kChatgpt,
        "the services with an account speak through their site");
}

void CheckPrivateWindowInPrelude() {
  const std::string prelude =
      ReaderPrelude(kToken, Tables(), {.isPrivateWindow = true});
  Check(prelude.find("const isPrivateWindow = true;\n") != std::string::npos,
        "the window says it is InPrivate");
  Check(ReaderPrelude(kToken, Tables(), {})
                .find("const isPrivateWindow = false;\n") != std::string::npos,
        "and says it is not");
  Check(prelude.find(
            "const accountServices = [\"Anthropic\", \"OpenAI\", ];\n") !=
            std::string::npos,
        "the accounts are the services' own list");
}

void CheckEdgesLanguagesInPrelude() {
  Check(ReaderPrelude(kToken, {}, {.hasEdgesLanguages = true})
                .find("const hasEdgesLanguages = true;\n") != std::string::npos,
        "Microsoft's voices follow the page");
  Check(
      ReaderPrelude(kToken, {}, {})
              .find("const hasEdgesLanguages = false;\n") != std::string::npos,
      "only when that is on");
}

void CheckPickedVoice() {
  Check(ReaderPrelude(kToken, Tables(), {}).find("const keptPick = null;\n") !=
            std::string::npos,
        "no voice is kept before a pick");
  Check(ReaderPrelude(kToken, Tables(),
                      {.keptPick = "{\"added\":\"google-nova\"}"})
                .find("const keptPick = {\"added\":\"google-nova\"};\n") !=
            std::string::npos,
        "the kept pick is the script's");
  const std::string mark = LanguageMark(kToken);
  Check(ScriptNoteOf(mark + "pick", kToken) == ScriptNote::kPick,
        "a text that tells the pick");
  Check(ScriptNoteOf(mark + "language", kToken) == ScriptNote::kPageLanguage,
        "a text that tells the page's language");
  Check(!ScriptNoteOf(mark + "google-pick", kToken),
        "a voice's text is no note");
  Check(!ScriptNoteOf("pick", kToken), "an unmarked text is none");
  Check(!ScriptNoteOf(mark + "pick", ""), "without a token there is none");
}

// A reader that is open keeps the state of the copy of the DLL that was there
// before: only its version tells whether its code is this one.
void CheckCodeVersion() {
  const auto versionOf = [](const std::string& prelude) {
    const size_t from = prelude.find("const version = ");
    return prelude.substr(from, prelude.find('\n', from) - from);
  };
  const std::string one = ReaderPrelude(kToken, Tables(), {});
  Check(one.find("const version = \"") != std::string::npos,
        "the prelude names its version", one);
  Check(versionOf(one) ==
            versionOf(ReaderPrelude(
                "other", {}, {.isPrivateWindow = true, .keptPick = "null"})),
        "the lists, the token and the pick don't change it");
  Check(one.find("stateLeft.version !== version") != std::string::npos,
        "a state of another version is replaced");
}

}  // namespace

}  // namespace edgeplus::voices

int main() {
  return edgeplus::test::RunAll(
      {&edgeplus::voices::CheckScriptText, &edgeplus::voices::CheckPickedVoice,
       &edgeplus::voices::CheckEdgesLanguagesInPrelude,
       &edgeplus::voices::CheckCodeVersion,
       &edgeplus::voices::CheckEveryScriptNamesTheSameState,
       &edgeplus::voices::CheckTablesInPrelude,
       &edgeplus::voices::CheckVoiceNames,
       &edgeplus::voices::CheckTokenInPrelude,
       &edgeplus::voices::CheckVoiceMarked,
       &edgeplus::voices::CheckLanguagesOfOthers,
       &edgeplus::voices::CheckPrivatePick,
       &edgeplus::voices::CheckPrivateWindowInPrelude});
}
