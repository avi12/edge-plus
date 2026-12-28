// voices_folder.h — the folder that keeps the last list of each service's voices
// and the voice last picked. Rust names, writes and deletes the files in it.
#pragma once
#include <string>
#include "core/shared/data_file.h"

namespace edgeplus::voices {

inline constexpr wchar_t kDataFolder[] = L"\\EdgePlus";

// Empty when %LOCALAPPDATA% is unset.
[[nodiscard]] inline std::wstring VoicesFolderPath() {
  return data_file::LocalAppDataWidePath(kDataFolder);
}

}  // namespace edgeplus::voices
