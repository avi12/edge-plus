// check.h — the harness every unit test here shares: Check() states one fact,
// and RunAll() is a test program's main.
#pragma once
#include <cstdio>
#include <cstdlib>
#include <initializer_list>
#include <string>

namespace edgeplus::test {

// A failed check ends the run: the checks after it read results it vouched for.
struct CheckFailed {};

inline constinit int g_checks = 0;

// `got` is what came instead, for the failure line.
inline void Check(bool isOk, const char* what, const std::string& got = "") {
  g_checks++;
  if (!isOk) {
    std::printf("FAIL: %s %s\n", what, got.c_str());
    throw CheckFailed{};
  }
}

using CheckGroup = void (*)();

// Runs every group and returns the program's exit code.
[[nodiscard]] inline int RunAll(std::initializer_list<CheckGroup> groups) {
  try {
    for (const CheckGroup runGroup : groups) {
      runGroup();
    }
  } catch (const CheckFailed&) {
    return EXIT_FAILURE;
  } catch (...) {
    std::printf("FAIL: an unexpected exception\n");
    return EXIT_FAILURE;
  }
  std::printf("OK: %d checks passed\n", g_checks);
  return EXIT_SUCCESS;
}

}  // namespace edgeplus::test
