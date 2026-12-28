// remix_colors_store.h — the light and dark colour pair of Create a remix's
// Appearance remixes (remix_colors.h), kept in a file of the DLL's own in the
// Edge+ data folder and held here while the remix switch is on. The pair is
// global, as the theme pair is: one colour per Edge mode for every Appearance
// remix, applied at script build time (remix_darkmode.h). UI thread.
#pragma once
#include <windows.h>
#include <string>
#include "core/shared/data_file.h"
#include "core/log.h"
#include "theme/remix/colors/remix_colors.h"

namespace edgeplus::remix_colors_store {

inline constexpr char kRelativePath[] = "\\EdgePlus\\remix-colors.txt";
// A pair's text is a few dozen bytes.
inline constexpr DWORD kMaxFileBytes = 256;

inline constinit remix_colors::Pair g_pair{};

inline void Load() {
  g_pair = remix_colors::Pair{};
  remix_colors::Pair loaded;
  if (remix_colors::ParsePair(
          data_file::ReadWhole(kRelativePath, kMaxFileBytes), &loaded)) {
    g_pair = loaded;
  }
}

inline void Save(const remix_colors::Pair& pair) {
  g_pair = pair;
  const std::string text = remix_colors::FormatPair(pair);
  const bool isSaved = data_file::WriteAtomically(
      kRelativePath, text.data(), static_cast<DWORD>(text.size()));
  if (!isSaved) {
    Log("[remix-theme] could not save the colour pair (error %lu, %s)",
        GetLastError(), kRelativePath);
    return;
  }
  Log("[remix-theme] colour pair saved: %s", text.c_str());
}

}  // namespace edgeplus::remix_colors_store
