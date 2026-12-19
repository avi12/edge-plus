// Unit tests for chat_target.h.
#include <cstring>
#include "check.h"
#include "assistant/chat_target.h"

namespace edgeplus::chat_target {

using test::Check;

namespace {

bool IsFilled(const char* text) {
  return (text != nullptr) && text[0] != '\0';
}

bool IsFullyDescribed(const Target& target) {
  return IsFilled(target.name) && IsFilled(target.answerSelectors) &&
         IsFilled(target.stopSelectors) && IsFilled(target.dialogSelectors) &&
         IsFilled(target.composerSelectors) && IsFilled(target.sendSelectors) &&
         IsFilled(target.noticeText);
}

void RunChecks() {
  Check(std::strcmp(kCopilotTarget.name, "Copilot") == 0,
        "Copilot is called Copilot");
  Check(IsFullyDescribed(kCopilotTarget), "the row fills every column");
}

}  // namespace

}  // namespace edgeplus::chat_target

int main() {
  return edgeplus::test::RunAll({&edgeplus::chat_target::RunChecks});
}
