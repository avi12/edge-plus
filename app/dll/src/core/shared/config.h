// config.h — the panel's live configuration of this DLL: the wire struct the
// panel writes to the config file, mirrored field-for-field in
// app/panel/src-tauri/src/dll/config_wire.rs.
#pragma once
#include <windows.h>
#include <algorithm>
#include <cstddef>
#include <iterator>
#include <cstdint>
#include <cstring>
#include <string>
#include "core/shared/data_file.h"

namespace edgeplus::config {

// An extension id (32 chars) with slack.
// @share WireIdCapacity
inline constexpr uint32_t kIdCapacity = 64;

// Fixed-size and trivially-copyable so it crosses the process boundary as plain
// bytes. Each switch is 1 for on.
struct Wire {
  uint32_t splitActive;
  uint32_t themingActive;
  uint32_t protocolHandlersActive;  // ask to handle links, like Chrome
  uint32_t lightLength;             // 0 = default theme
  uint32_t darkLength;              // 0 = default theme
  char lightId[kIdCapacity];
  char darkId[kIdCapacity];
  // Appended after the ids, so a DLL built before each still reads the fields
  // above it and a file written before it still loads (as off).
  uint32_t reserved;  // once the chosen assistant; the panel writes 0, unread
  uint32_t enhancedFindActive;
  uint32_t webUiFollowsThemeActive;
  uint32_t livePreviewActive;
  // With theming on. Was the cut-corner tabs' switch, which the skin replaced
  // in the same place, so a file written before carries over.
  uint32_t cyberpunkSkinActive;
  uint32_t readingThemeActive;  // its two themes are kept by reading_mode.h
  // The theme Edge+ is installing without being asked to wear it: when Edge
  // would make it the active one, theme_hold.h keeps it installed but off.
  uint32_t holdLength;  // 0 = none
  char holdId[kIdCapacity];
  uint32_t remixThemeActive;        // Create a remix's pages, remix_mode.h
  uint32_t remoteDebuggingActive;   // "Allow this session", remote_debugging.h
  uint32_t googleVoicesActive;      // Google's voices in Read Aloud, voices/
  uint32_t claudeVoicesActive;      // Claude's there too, through claude.ai
  uint32_t chatgptVoicesActive;     // ChatGPT's too, through chatgpt.com
  uint32_t audioOutputActive;       // where to hear them all, in the voice box
  uint32_t voicesByLanguageActive;  // Microsoft's voices by language, there too
};
// ConfigWire.cs writes exactly this many bytes, so the struct must stay packed.
// A panel that still writes the two reading themes after the switch (180 bytes)
// is read for its first sizeof(Wire) bytes.
// @share WireFieldCount
inline constexpr size_t kWireFieldCount = 19;
// @share WireIdCount
inline constexpr size_t kWireIdCount = 3;
static_assert(sizeof(Wire) == kWireFieldCount * sizeof(uint32_t) +
                                  kWireIdCount * size_t{kIdCapacity},
              "Wire must stay packed as ConfigWire.cs writes it");

// The sizes a config file may have: this Wire's, and each file's written
// before an appended field existed.
inline constexpr DWORD kKnownWireSizes[] = {
    sizeof(Wire),
    offsetof(Wire, audioOutputActive),
    offsetof(Wire, chatgptVoicesActive),
    offsetof(Wire, claudeVoicesActive),
    offsetof(Wire, googleVoicesActive),
    offsetof(Wire, remoteDebuggingActive),
    offsetof(Wire, holdLength),
    offsetof(Wire, remixThemeActive),
    offsetof(Wire, readingThemeActive),
    offsetof(Wire, cyberpunkSkinActive),
    offsetof(Wire, livePreviewActive),
    offsetof(Wire, webUiFollowsThemeActive),
    offsetof(Wire, enhancedFindActive),
    offsetof(Wire, reserved),
};

// A DLL injected into an already-open Edge reads the current state here at
// load; on a change the panel rewrites it and signals kConfigEvent.
// @share ConfigFileRelativePath
inline constexpr char kFileRelativePath[] = "\\EdgePlus\\edgeplus-config.bin";

[[nodiscard]] inline bool LoadFromFile(Wire* out) {
  const std::string bytes =
      data_file::ReadWhole(kFileRelativePath, sizeof(Wire));
  const bool isKnownSize = std::ranges::find(kKnownWireSizes, bytes.size()) !=
                           std::end(kKnownWireSizes);
  if (!isKnownSize) {
    return false;
  }
  *out = Wire{};
  std::memcpy(out, bytes.data(), bytes.size());
  return true;
}

}  // namespace edgeplus::config
