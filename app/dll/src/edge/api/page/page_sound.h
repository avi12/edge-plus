// page_sound.h — which playback device a page is heard from: the output Edge
// prefers for it, which the page isn't told of. What it plays moves there at
// once, and what it plays later starts there, until it is navigated away.
#pragma once
#include <array>
#include <cstdint>
#include <string>
#include <string_view>
#include <utility>
#include "edge/api/binding.h"
#include "edge/api/callback.h"
#include "edge/api/io_thread.h"
#include "edge/api/strings.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

// What Edge calls Windows' default device, whichever that is at the time. The
// others have the id Windows gives them.
inline constexpr std::string_view kDefaultOutputId = "default";

// A content::GlobalRenderFrameHostToken: it names a frame on any thread, also
// when the frame is gone.
struct FrameToken {
  alignas(8) std::array<uint8_t, edge155::off::GLOBALFRAMETOKEN_size> bytes{};
};

[[nodiscard]] inline FrameToken TokenOf(const void* frame) {
  FrameToken token;
  using TokenFn = void*(__fastcall*)(const void*, FrameToken*);
  Callable<TokenFn>(edge155::rva::RenderFrameHostImpl_GetGlobalFrameToken)(
      frame, &token);
  return token;
}

// Has the page of the main frame `frame` heard from the device `outputId`.
inline void SetPageOutput(const void* frame, std::string outputId) {
  RunOnIoThread([token = TokenOf(frame), outputId = std::move(outputId)] {
    using ManagerFn = void*(__fastcall*)();
    const void* outputs = Callable<ManagerFn>(
        edge155::rva::MediaStreamManager_GetPreferredOutputManagerInstance)();
    if (!outputs) {
      return;
    }
    const StdStringView id = MakeStdStringView(outputId);
    // Edge calls it without asking whether there is one.
    const void* onSwitched = MakeCallback([](const void*) {
    });
    using SetFn = void(__fastcall*)(const void*, const FrameToken*,
                                    const StdStringView*, const void**);
    Callable<SetFn>(edge155::rva::PreferredAudioOutputs_SetPreferredSinkId)(
        outputs, &token, &id, &onSwitched);
  });
}

}  // namespace edgeplus::edge
