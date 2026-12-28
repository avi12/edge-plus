// voices_file.h — where the last list of a service's voices is kept: a file of
// Edge+'s data folder that the speaker in Rust writes whenever a list was read,
// and that is deleted when the service's switch goes off. It holds what the
// service said of each voice, nothing of the account.
#pragma once
#include <string>
#include "core/shared/data_file.h"
#include "voices/edge/engine/speech_engine.g.h"

namespace edgeplus::voices {

inline constexpr wchar_t kDataFolder[] = L"\\EdgePlus";

// Empty when %LOCALAPPDATA% is unset.
[[nodiscard]] inline std::wstring VoicesFolderPath() {
  return data_file::LocalAppDataWidePath(kDataFolder);
}

// With what an interrupted save leaves beside the file.
inline void RemoveVoicesFile(Service service) {
  const std::wstring folder = VoicesFolderPath();
  const std::wstring_view name = VoicesFileNameOf(service);
  const bool hasFile = !folder.empty() && !name.empty();
  if (!hasFile) {
    return;
  }
  const std::wstring path = folder + L"\\" + std::wstring(name);
  data_file::Remove(path);
  data_file::Remove(path + L".part");
}

}  // namespace edgeplus::voices
