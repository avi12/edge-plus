// readers.h — the pages Read Aloud was opened in, and running a script beside
// Edge's own reader script in each: the same frames and the same world Edge puts
// that one in. UI thread only.
#pragma once
#include <cstdint>
#include <functional>
#include <map>
#include <string>
#include <string_view>
#include <vector>
#include "edge/api/binding.h"
#include "edge/api/page/scripts.h"
#include "edge/api/page/web_contents.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

// LearningToolsHelper::GetContentType's answers.
enum class ReaderPageKind : int32_t {
  kWebPage = 0,
  kReadingView = 1,
  kPdf = 2,
};

// The page's edge::learning_tools::ReadAloudManagerImpl; null when nothing was
// ever read in it.
[[nodiscard]] inline void* ReadAloudManagerOf(void* webContents) {
  using GetUserDataFn = void*(__fastcall*)(void*, const void*);
  void* learningTools =
      Callable<GetUserDataFn>(edge155::rva::SupportsUserData_GetUserData)(
          SubobjectAt(webContents, edge155::off::WEBCONTENTS_user_data),
          At(edge155::rva::LearningToolsHelper_userDataKey));
  return learningTools
             ? Field<void*>(
                   learningTools,
                   edge155::off::LEARNINGTOOLSHELPER_read_aloud_manager)
             : nullptr;
}

[[nodiscard]] inline ReaderPageKind ReaderPageKindOf(const void* manager) {
  return static_cast<ReaderPageKind>(
      Field<int32_t>(manager, edge155::off::READALOUDMANAGER_content_type));
}

// The live frames of `webContents` that hold Edge's reader script: every one of
// a web page, the one that shows the document otherwise.
[[nodiscard]] inline std::vector<void*> ReaderFrames(void* webContents,
                                                     void* manager) {
  std::vector<void*> frames;
  const bool isWebPage = ReaderPageKindOf(manager) == ReaderPageKind::kWebPage;
  if (isWebPage) {
    frames = FramesOf(webContents);
  } else {
    using GetFrameFn = void*(__fastcall*)(void*);
    frames.push_back(Callable<GetFrameFn>(
        edge155::rva::WebContentsHelperImpl_GetRenderFrameHostToUse)(
        Field<void*>(manager, edge155::off::READALOUDMANAGER_helper)));
  }
  std::erase_if(frames, [](const void* frame) {
    return !IsFrameLive(frame);
  });
  return frames;
}

// The script for the readers of one profile, whose BrowserContext is given.
using ScriptForProfile = std::function<std::string(const void* browserContext)>;

// Runs the script that `scriptFor` makes for each profile wherever Edge's reader
// script is, in every tab of every window and profile, whether it is reading or
// not. Pages in the back/forward cache are not reached. No answer is asked for:
// a sleeping tab gives it when it wakes, and this DLL may be gone by then.
// Returns how many frames were reached.
inline int RunInReaders(const ScriptForProfile& scriptFor) {
  const void* noCallback = nullptr;
  int reachedCount = 0;
  std::map<const void*, std::string> scripts;
  for (void* webContents : AllWebContents()) {
    void* manager = ReadAloudManagerOf(webContents);
    if (!manager) {
      continue;
    }
    const void* browserContext = BrowserContextOf(webContents);
    if (!scripts.contains(browserContext)) {
      scripts.emplace(browserContext, scriptFor(browserContext));
    }
    const std::string& utf8Script = scripts.at(browserContext);
    const bool isInMainWorld =
        ReaderPageKindOf(manager) == ReaderPageKind::kReadingView;
    for (const void* frame : ReaderFrames(webContents, manager)) {
      const bool canRun = !isInMainWorld || CanRunInMainWorld(frame);
      if (!canRun) {
        continue;
      }
      if (isInMainWorld) {
        ExecuteMainWorldScriptInFrame(frame, utf8Script, &noCallback);
      } else {
        ExecuteScriptInFrame(frame, utf8Script, &noCallback,
                             edge155::off::kReadAloudWorldId);
      }
      reachedCount++;
    }
  }
  return reachedCount;
}

// The same script in every reader.
inline int RunInReaders(std::string_view utf8Script) {
  return RunInReaders([utf8Script](const void*) {
    return std::string(utf8Script);
  });
}

}  // namespace edgeplus::edge
