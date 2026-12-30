// read_aloud_skin_mode.h — puts the Cyberpunk skin on Read Aloud's open pages, and
// takes it off. Edge keeps both pages for a window's life, so this runs as the
// skin is switched and as a page is made (box_detours.h). UI thread.
#pragma once
#include <string>
#include "chrome/tabs/tab_shape.h"
#include "edge/api/page/scripts.h"
#include "edge/api/speech/voice_box.h"
#include "theme/skin/page_skin.h"
#include "theme/skin/read_aloud_skin.h"

namespace edgeplus::read_aloud_skin_mode {

inline void ApplyToPages() {
  const std::string script =
      tab_shape::g_isCyberpunkSkinOn
          ? page_skin::PaintScript(read_aloud_skin::Style())
          : page_skin::RemoveScript();
  for (void* page : edge::LiveReadAloudPages()) {
    edge::RunScriptUnanswered(page, script);
  }
}

}  // namespace edgeplus::read_aloud_skin_mode
