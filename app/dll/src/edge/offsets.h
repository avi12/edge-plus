// Edge split-view ABI, pinned to the msedge.dll build named by kVersion* below.
// Single source of truth in code; the prose is docs/re/split-view-abi.md.
// Every value is a module-relative RVA or a struct field offset verified from the
// public PDB + disassembly. Re-verify after an Edge update
// (`edge-re port-offsets`, tools/re/README.md).
#pragma once
#include <cstdint>

namespace edgeplus::edge155 {

// The build these offsets belong to (the module's file version,
// major.minor.build.revision). verify.h refuses to hook anything else.
// The @share markers hand the build to the panel's core, which holds the DLL
// back from any other (tools/Export-SharedConstants.ps1).
// @share EdgeModule
inline constexpr wchar_t kModule[] = L"msedge.dll";
// @share EdgeVersionMajor
inline constexpr int kVersionMajor = 159;
// @share EdgeVersionMinor
inline constexpr int kVersionMinor = 0;
// @share EdgeVersionBuild
inline constexpr int kVersionBuild = 4402;
// @share EdgeVersionRevision
inline constexpr int kVersionRevision = 78;
// The feature bits (signatures::Feature) whose entries below were not ported to
// this build yet: they keep an older build's addresses, so the DLL stands them
// down (resolve.h) instead of hooking code they do not point at.
inline constexpr uint16_t kFeaturesAwaitingPort = 0;
// The preferred load address the PDB and the disassembly are written against.
inline constexpr uintptr_t kImageBase = 0x180000000;

}  // namespace edgeplus::edge155

// The entries, in parts that keep this order (tools/re reads them as one text:
// the `rva` parts, then unplaced, then the `off` parts).
#include "edge/offsets/addresses/rva_split_build.h"
#include "edge/offsets/addresses/rva_split_close.h"
#include "edge/offsets/addresses/rva_theming.h"
#include "edge/offsets/addresses/rva_features.h"
#include "edge/offsets/addresses/rva_network.h"
#include "edge/offsets/addresses/rva_toast.h"
#include "edge/offsets/unplaced.h"
#include "edge/offsets/fields/off_core.h"
#include "edge/offsets/fields/off_theme.h"
#include "edge/offsets/fields/off_split.h"
#include "edge/offsets/fields/off_views.h"
#include "edge/offsets/fields/off_assistant.h"
#include "edge/offsets/fields/off_speech.h"
#include "edge/offsets/fields/off_network.h"
#include "edge/offsets/fields/off_toast.h"
