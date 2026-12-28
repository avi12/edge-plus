// data_file.h — the small files the DLL keeps under %LOCALAPPDATA% (the Edge+
// data folder): the path to one, and reading or writing one whole. Best effort:
// a file that cannot be read reads as empty, and one that cannot be written is
// left as it was.
#pragma once
#include <windows.h>
#include <string>
#include <string_view>
#include "core/handles.h"

namespace edgeplus::data_file {

inline constexpr char kLocalAppDataVariable[] = "LOCALAPPDATA";
inline constexpr char kTemporarySuffix[] = ".tmp";

// Empty when %LOCALAPPDATA% is unset.
[[nodiscard]] inline std::string LocalAppDataPath(const char* relativePath) {
  char localAppData[MAX_PATH] = {};
  const DWORD length =
      GetEnvironmentVariableA(kLocalAppDataVariable, localAppData, MAX_PATH);
  const bool isBadLength = length == 0 || length >= MAX_PATH;
  if (isBadLength) {
    return std::string();
  }
  return std::string(localAppData, length) + relativePath;
}

// As above, in UTF-16, for a folder with letters the ANSI code page lacks.
[[nodiscard]] inline std::wstring LocalAppDataWidePath(
    const wchar_t* relativePath) {
  wchar_t localAppData[MAX_PATH] = {};
  const DWORD length =
      GetEnvironmentVariableW(L"LOCALAPPDATA", localAppData, MAX_PATH);
  const bool isBadLength = length == 0 || length >= MAX_PATH;
  if (isBadLength) {
    return std::wstring();
  }
  return std::wstring(localAppData, length) + relativePath;
}

// Deletes the file; nothing happens when there is none.
inline void Remove(const std::wstring& path) {
  if (!path.empty()) {
    DeleteFileW(path.c_str());
  }
}

// Up to `maxBytes` of the file; empty when it is missing or cannot be read.
[[nodiscard]] inline std::string ReadWhole(const char* relativePath,
                                           DWORD maxBytes) {
  const std::string path = LocalAppDataPath(relativePath);
  if (path.empty()) {
    return std::string();
  }
  const handles::UniqueHandle file{
      CreateFileA(path.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr,
                  OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr)};
  if (!file) {
    return std::string();
  }
  std::string bytes(maxBytes, '\0');
  DWORD read = 0;
  const bool isRead =
      ReadFile(file.Get(), bytes.data(), maxBytes, &read, nullptr) != 0;
  bytes.resize(isRead ? read : 0);
  return bytes;
}

// Replaces the file with `bytes`; false when it could not be opened.
[[nodiscard]] inline bool WriteWhole(const char* relativePath,
                                     std::string_view bytes) {
  const std::string path = LocalAppDataPath(relativePath);
  if (path.empty()) {
    return false;
  }
  const handles::UniqueHandle file{CreateFileA(path.c_str(), GENERIC_WRITE, 0,
                                               nullptr, CREATE_ALWAYS,
                                               FILE_ATTRIBUTE_NORMAL, nullptr)};
  if (!file) {
    return false;
  }
  DWORD written = 0;
  WriteFile(file.Get(), bytes.data(), static_cast<DWORD>(bytes.size()),
            &written, nullptr);
  return true;
}

// For a file the panel reads: written whole to a temporary file and moved over
// the old one, so the panel never reads half of it.
inline void WriteAtomically(const char* relativePath, const void* bytes,
                            DWORD size) {
  const std::string path = LocalAppDataPath(relativePath);
  if (path.empty()) {
    return;
  }
  const std::string temporaryPath = path + kTemporarySuffix;
  {
    const handles::UniqueHandle file{
        CreateFileA(temporaryPath.c_str(), GENERIC_WRITE, 0, nullptr,
                    CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr)};
    if (!file) {
      return;
    }
    DWORD written = 0;
    const bool isWritten =
        WriteFile(file.Get(), bytes, size, &written, nullptr) != FALSE;
    if (!isWritten) {
      return;
    }
  }
  MoveFileExA(temporaryPath.c_str(), path.c_str(), MOVEFILE_REPLACE_EXISTING);
}

}  // namespace edgeplus::data_file
