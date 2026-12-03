// running_image.h — the running msedge.dll read for resolve.h: its code, its
// exception table and the addresses its instructions name.
#pragma once
#include <windows.h>
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <optional>
#include <span>
#include "core/handles.h"
#include "edge/resolve/resolution.h"
#include "edge/resolve/signature.h"

namespace edgeplus::resolve {

namespace signatures = ::edgeplus::edge155::signatures;

// The running msedge.dll's code and the image's own list of function starts.
struct Image {
  uintptr_t base = 0;
  uint32_t size = 0;
  uint32_t timestamp = 0;
  uint32_t textRva = 0;
  uint32_t textSize = 0;
  uint32_t textRawOffset = 0;  // where .text sits in the file on disk
  const RUNTIME_FUNCTION* functions = nullptr;
  size_t functionCount = 0;
};

inline constexpr char kTextSectionName[] = ".text";

[[nodiscard]] inline std::optional<Image> ReadImage(uintptr_t base) {
  const auto* dos = reinterpret_cast<const IMAGE_DOS_HEADER*>(base);
  const bool hasDosSignature = dos->e_magic == IMAGE_DOS_SIGNATURE;
  if (!hasDosSignature) {
    return std::nullopt;
  }
  const auto* ntHeaders =
      reinterpret_cast<const IMAGE_NT_HEADERS64*>(base + dos->e_lfanew);
  const bool hasNtSignature = ntHeaders->Signature == IMAGE_NT_SIGNATURE;
  if (!hasNtSignature) {
    return std::nullopt;
  }
  Image image;
  image.base = base;
  image.size = ntHeaders->OptionalHeader.SizeOfImage;
  image.timestamp = ntHeaders->FileHeader.TimeDateStamp;
  const IMAGE_SECTION_HEADER* section = IMAGE_FIRST_SECTION(ntHeaders);
  for (WORD i = 0; i < ntHeaders->FileHeader.NumberOfSections; i++) {
    const bool isText =
        std::strncmp(reinterpret_cast<const char*>(section[i].Name),
                     kTextSectionName, IMAGE_SIZEOF_SHORT_NAME) == 0;
    if (isText) {
      image.textRva = section[i].VirtualAddress;
      image.textSize =
          std::min(section[i].Misc.VirtualSize, section[i].SizeOfRawData);
      image.textRawOffset = section[i].PointerToRawData;
    }
  }
  const IMAGE_DATA_DIRECTORY& exceptions =
      ntHeaders->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXCEPTION];
  image.functions = reinterpret_cast<const RUNTIME_FUNCTION*>(
      base + exceptions.VirtualAddress);
  image.functionCount = exceptions.Size / sizeof(RUNTIME_FUNCTION);
  const bool isUsable = image.textSize != 0 && image.functionCount != 0;
  return isUsable ? std::optional<Image>(image) : std::nullopt;
}

// The code to search. Preferably msedge.dll as the file on disk has it: the
// loaded copy carries whatever has been written over it since (another hook's
// jump in a function's first bytes, the patches this DLL itself leaves behind
// across a hot reload), none of which a signature of the build's own bytes
// matches. The file is used only if it is the very build that is loaded.
class CodeView {
 public:
  CodeView(const Image& image, HMODULE module) {
    wchar_t path[MAX_PATH];
    const bool hasPath = GetModuleFileNameW(module, path, MAX_PATH) != 0;
    if (hasPath) {
      MapFile(path, image);
    }
    if (!view_) {
      text_ = std::span<const uint8_t>(
          reinterpret_cast<const uint8_t*>(image.base + image.textRva),
          image.textSize);
    }
  }
  ~CodeView() {
    if (view_) {
      UnmapViewOfFile(view_);
    }
  }
  CodeView(const CodeView&) = delete;
  CodeView& operator=(const CodeView&) = delete;
  CodeView(CodeView&&) = delete;
  CodeView& operator=(CodeView&&) = delete;

  [[nodiscard]] std::span<const uint8_t> Text() const {
    return text_;
  }
  [[nodiscard]] bool IsFromDisk() const {
    return view_ != nullptr;
  }

 private:
  void MapFile(const wchar_t* path, const Image& image) {
    const handles::UniqueHandle file{
        CreateFileW(path, GENERIC_READ,
                    FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                    nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr)};
    if (!file) {
      return;
    }
    const handles::UniqueHandle mapping{
        CreateFileMappingW(file.Get(), nullptr, PAGE_READONLY, 0, 0, nullptr)};
    if (!mapping) {
      return;
    }
    const void* const view =
        MapViewOfFile(mapping.Get(), FILE_MAP_READ, 0, 0, 0);
    if (!view) {
      return;
    }
    const auto* dos = static_cast<const IMAGE_DOS_HEADER*>(view);
    const auto* ntHeaders = reinterpret_cast<const IMAGE_NT_HEADERS64*>(
        static_cast<const uint8_t*>(view) + dos->e_lfanew);
    const bool isSameBuild =
        ntHeaders->FileHeader.TimeDateStamp == image.timestamp &&
        ntHeaders->OptionalHeader.SizeOfImage == image.size;
    if (!isSameBuild) {
      UnmapViewOfFile(view);
      return;
    }
    view_ = view;
    text_ = std::span<const uint8_t>(
        static_cast<const uint8_t*>(view) + image.textRawOffset,
        image.textSize);
  }

  const void* view_ = nullptr;
  std::span<const uint8_t> text_;
};

// How long the function starting at rva is, by the exception table; 0 when no
// function starts there.
[[nodiscard]] inline uint32_t FunctionSizeAt(const Image& image,
                                             uintptr_t rva) {
  const RUNTIME_FUNCTION* const end = image.functions + image.functionCount;
  const RUNTIME_FUNCTION* const found =
      std::lower_bound(image.functions, end, rva,
                       [](const RUNTIME_FUNCTION& function, uintptr_t wanted) {
                         return function.BeginAddress < wanted;
                       });
  const bool isStart = found != end && found->BeginAddress == rva;
  return isStart ? found->EndAddress - found->BeginAddress : 0;
}

[[nodiscard]] inline bool IsInText(const Image& image, uintptr_t rva) {
  return rva >= image.textRva && rva < image.textRva + image.textSize;
}

// The RIP-relative operand at `site + operandOffset`: the 4 displacement bytes
// after a ModRM byte of that form. The address it names, or nullopt when the
// bytes there are not such an instruction or the address is not in the image's
// data.
[[nodiscard]] inline std::optional<uintptr_t> DataAddressAt(
    const Image& image, uintptr_t displacementRva, uint8_t extraBytes) {
  constexpr uint8_t kModRmRipMask = 0xC7;
  constexpr uint8_t kModRmRipForm = 0x05;
  constexpr uintptr_t kDisplacementSize = 4;
  const auto* modRm =
      reinterpret_cast<const uint8_t*>(image.base + displacementRva - 1);
  const bool isRipForm = (*modRm & kModRmRipMask) == kModRmRipForm;
  if (!isRipForm) {
    return std::nullopt;
  }
  int32_t displacement = 0;
  std::memcpy(&displacement,
              reinterpret_cast<const void*>(image.base + displacementRva),
              sizeof(displacement));
  const uintptr_t target =
      displacementRva + kDisplacementSize + extraBytes +
      static_cast<uintptr_t>(static_cast<intptr_t>(displacement));
  const bool isData = target < image.size && !IsInText(image, target);
  return isData ? std::optional<uintptr_t>(target) : std::nullopt;
}

// Where the `call rel32` / `jmp rel32` whose 4 displacement bytes are at
// displacementRva lands: nullopt unless the opcode before them is one of those and
// the target starts a function of about the size the entry was signed with.
[[nodiscard]] inline std::optional<uintptr_t> CallTargetAt(
    const Image& image, uintptr_t displacementRva,
    const signatures::Entry& entry) {
  constexpr uint8_t kCallOpcode = 0xE8;
  constexpr uint8_t kJumpOpcode = 0xE9;
  constexpr uintptr_t kDisplacementSize = 4;
  const uint8_t opcode =
      *reinterpret_cast<const uint8_t*>(image.base + displacementRva - 1);
  const bool isRelativeBranch = opcode == kCallOpcode || opcode == kJumpOpcode;
  if (!isRelativeBranch) {
    return std::nullopt;
  }
  int32_t displacement = 0;
  std::memcpy(&displacement,
              reinterpret_cast<const void*>(image.base + displacementRva),
              sizeof(displacement));
  const uintptr_t target =
      displacementRva + kDisplacementSize +
      static_cast<uintptr_t>(static_cast<intptr_t>(displacement));
  const bool isInText = IsInText(image, target);
  if (!isInText) {
    return std::nullopt;
  }
  // A leaf thunk has no unwind entry (targetSize 0); anything else must start a
  // function about the size the entry was signed with.
  const bool hasKnownSize = entry.targetSize != 0;
  if (hasKnownSize) {
    const uint32_t size = FunctionSizeAt(image, target);
    const bool isExpectedFunction =
        size != 0 && resolution::IsSizePlausible(entry.targetSize, size);
    if (!isExpectedFunction) {
      return std::nullopt;
    }
  }
  const std::optional<signature::Pattern> opening =
      signature::Parse(entry.targetPattern);
  const std::span<const uint8_t> code(
      reinterpret_cast<const uint8_t*>(image.base + target),
      opening ? opening->bytes.size() : 0);
  const bool isOpeningAsSigned =
      !opening || signature::MatchesAt(code, 0, *opening);
  return isOpeningAsSigned ? std::optional<uintptr_t>(target) : std::nullopt;
}

}  // namespace edgeplus::resolve
