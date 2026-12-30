// Unit test for voices/edge/network/secret_text.h: no Edge.
#include <string>
#include <string_view>
#include <utility>
#include "check.h"
#include "voices/edge/network/secret_text.h"

using edgeplus::test::Check;
using edgeplus::test::RunAll;
using edgeplus::voices::network::SecretText;

namespace {

// Short enough for a std::string to leave a copy where it was.
constexpr std::string_view kToken = "Bearer abc";

void TestAMoveLeavesNoCopy() {
  SecretText first(kToken);
  const char* where = first.View().data();
  const SecretText second(std::move(first));
  Check(second.View() == kToken, "it is handed over whole",
        std::string(second.View()));
  Check(second.View().data() == where, "and is still in one place");
}

void TestAnotherTextTakesItsPlace() {
  SecretText text(kToken);
  text = SecretText("next");
  Check(text.View() == "next", "the new one", std::string(text.View()));
  Check(SecretText().View().empty(), "none is an empty one");
}

}  // namespace

int main() {
  return RunAll({TestAMoveLeavesNoCopy, TestAnotherTextTakesItsPlace});
}
