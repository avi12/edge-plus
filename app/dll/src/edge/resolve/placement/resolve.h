// resolve.h — finds offsets.h's entries again in an msedge.dll build the DLL was not
// reversed against. It reads the running image only through running_image.h; the
// patterns are signature.h's, the verdict resolution.h's, the
// table signatures.g.h (`edge-re new-signature-table`).
//
// It runs once, at load, when the build is not the pinned one: scan the code
// section for every entry's signatures in one pass, decide each entry, then
//   - fill translation.h so edge::At lands on the found addresses, and
//   - clear the bit of every feature that has an entry it could not place
//     (availability.h), so that feature stays off and the others keep working.
#pragma once
#include <windows.h>
#include <array>
#include <cstdint>
#include <optional>
#include <span>
#include <vector>
#include "core/address.h"
#include "core/log.h"
#include "edge/resolve/availability.h"
#include "edge/resolve/placement/body.h"
#include "edge/resolve/placement/build_relation.h"
#include "edge/resolve/placement/resolution.h"
#include "edge/resolve/signatures/signature.h"
#include "edge/resolve/signatures/signatures.g.h"
#include "edge/resolve/placement/translation.h"
#include "edge/resolve/placement/running_image.h"

namespace edgeplus::resolve {

struct Outcome {
  uint16_t availableFeatures = 0;
  size_t resolvedEntries = 0;
  size_t totalEntries = 0;
  size_t misplacedEntries = 0;  // found elsewhere than pinned
};

enum class RunMode {
  kApply,     // fill translation.h and availability.h
  kSelfTest,  // on the pinned build: change nothing, count the entries found
              // anywhere but where offsets.h says they are
};

// Whether the body of a placed entry, read from the code being searched, is
// the code it was signed from.
[[nodiscard]] inline bool IsBodyUnchanged(const Image& image,
                                          std::span<const uint8_t> text,
                                          const signatures::Body& body,
                                          uintptr_t anchor) {
  const bool hasBody = signatures::HasBody(body);
  const bool isAnchorPastOffset = anchor >= body.offset;
  const bool isUnanchored = !hasBody || !isAnchorPastOffset;
  if (isUnanchored) {
    return false;
  }
  const uintptr_t start = anchor - body.offset;
  const bool isInCode = start >= image.textRva &&
                        start - image.textRva + body.size <= text.size();
  if (!isInCode) {
    return false;
  }
  const bool isSizeAsListed =
      !body.isListed || FunctionSizeAt(image, start) == body.size;
  if (!isSizeAsListed) {
    return false;
  }
  return body::IsUnchanged(body,
                           text.subspan(start - image.textRva, body.size));
}

// Where an entry is in this build, or why it has no place.
struct Placement {
  resolution::Status status = resolution::Status::kUnsigned;
  std::optional<uintptr_t> rva;
  // Where its body's anchor is (signature_table.h's Body): the entry itself, or
  // for data the function that refers to it.
  uintptr_t anchor = 0;
};

[[nodiscard]] inline Placement PlaceEntry(
    const Image& image, const signatures::Entry& entry,
    const std::vector<std::vector<uintptr_t>>& hitsPerProbe,
    edge_build::Relation relation) {
  const bool isSite = entry.kind == signatures::EntryKind::kSite;
  const auto isPlausible = [&](uintptr_t rva) {
    if (isSite) {
      return IsInText(image, rva);
    }
    const uint32_t size = FunctionSizeAt(image, rva);
    return size != 0 && resolution::IsSizePlausible(entry.functionSize, size);
  };
  const resolution::Verdict verdict =
      resolution::Decide(entry, hitsPerProbe, relation, isPlausible);
  const bool isUnresolved = verdict.status != resolution::Status::kResolved;
  if (isUnresolved) {
    return {.status = verdict.status};
  }
  const uintptr_t operandRva = verdict.rva + entry.operandOffset;
  constexpr Placement kRejected{.status = resolution::Status::kRejected};
  switch (entry.kind) {
    case signatures::EntryKind::kInside:
      return {verdict.status, operandRva, operandRva};
    case signatures::EntryKind::kCallee: {
      const std::optional<uintptr_t> callee =
          CallTargetAt(image, operandRva, entry);
      return callee ? Placement{verdict.status, callee, *callee} : kRejected;
    }
    case signatures::EntryKind::kData: {
      const std::optional<uintptr_t> referenced =
          DataAddressAt(image, operandRva, entry.operandExtra);
      if (!referenced) {
        return kRejected;
      }
      return {verdict.status,
              *referenced + static_cast<intptr_t>(entry.dataDelta),
              verdict.rva};
    }
    default:
      return {verdict.status, verdict.rva, verdict.rva};
  }
}

// The scanner's id of each probe of an entry; kNoProbe where it has none.
using ProbeIds = std::array<size_t, signatures::kProbesPerEntry>;
inline constexpr size_t kNoProbe = ~size_t{0};

[[nodiscard]] inline ProbeIds AddProbes(const signatures::Entry& entry,
                                        signature::MultiScanner* scanner) {
  ProbeIds ids{};
  ids.fill(kNoProbe);
  for (size_t i = 0; i < entry.probes.size(); i++) {
    if (signatures::IsEmpty(entry.probes[i])) {
      continue;
    }
    std::optional<signature::Pattern> pattern =
        signature::Parse(entry.probes[i].pattern);
    if (pattern) {
      ids[i] = scanner->Add(std::move(*pattern));
    }
  }
  return ids;
}

// The RVAs each probe of an entry matched.
[[nodiscard]] inline std::vector<std::vector<uintptr_t>> HitsOfEntry(
    const Image& image, const signature::MultiScanner& scanner,
    const ProbeIds& ids) {
  std::vector<std::vector<uintptr_t>> hitsPerProbe(ids.size());
  for (size_t i = 0; i < ids.size(); i++) {
    const bool hasProbe = ids[i] != kNoProbe;
    if (!hasProbe) {
      continue;
    }
    for (const size_t position : scanner.HitsOf(ids[i])) {
      hitsPerProbe[i].push_back(image.textRva + position);
    }
  }
  return hitsPerProbe;
}

// Logged on every run: on another build it is the new address a port writes
// into offsets.h.
inline void LogMisplaced(const signatures::Entry& entry, uintptr_t rva) {
  Log("[resolve] %s: found at 0x%llx, offsets.h says 0x%llx", entry.name,
      static_cast<unsigned long long>(rva),
      static_cast<unsigned long long>(entry.pinnedRva));
}

// Every one is logged: the list is what a port has to look at, feature by
// feature. `changedRva` is where a changed entry now sits, for a port to start
// reading at; 0 for the rest.
inline void LogUnplaced(const signatures::Entry& entry,
                        resolution::Status status, uintptr_t changedRva) {
  Log("[resolve] %s (rva 0x%llx, features 0x%02x): %s at 0x%llx", entry.name,
      static_cast<unsigned long long>(entry.pinnedRva), entry.features,
      resolution::DescribeStatus(status),
      static_cast<unsigned long long>(changedRva));
}

struct PlacedEntry {
  edge::translation::Placement placement;
  uint16_t features = 0;
};

// An entry stays usable while at least one feature that calls it is available;
// one only a stood-down feature calls is withdrawn, so a half-installed feature
// cannot hook it.
inline void Apply(std::span<const PlacedEntry> placed,
                  uint16_t availableFeatures) {
  std::vector<edge::translation::Placement> usable;
  for (const PlacedEntry& entry : placed) {
    const bool isUsed = (entry.features & availableFeatures) != 0;
    if (isUsed) {
      usable.push_back(entry.placement);
    }
  }
  edge::translation::Fill(std::move(usable));
  edge::translation::g_isActive = true;
  availability::g_features = availableFeatures;
}

// Resolve every entry of signatures::kEntries against the image at `base`, fill
// translation.h and availability.h. translation stays inactive (every address
// unplaced) when the image cannot be read at all.
[[nodiscard]] inline Outcome Run(uintptr_t base, edge_build::Relation relation,
                                 RunMode mode = RunMode::kApply) {
  Outcome outcome;
  outcome.totalEntries = std::size(signatures::kEntries);
  const bool isApplying = mode == RunMode::kApply;
  const std::optional<Image> image = ReadImage(base);
  if (!image) {
    Log("[resolve] cannot read msedge.dll's sections");
    edge::translation::g_isActive = isApplying;
    return outcome;
  }
  const ULONGLONG started = GetTickCount64();

  signature::MultiScanner scanner;
  std::vector<ProbeIds> probeIds;
  probeIds.reserve(outcome.totalEntries);
  for (const signatures::Entry& entry : signatures::kEntries) {
    probeIds.push_back(AddProbes(entry, &scanner));
  }
  const CodeView code(*image, FromAddress<HMODULE>(base));
  Log("[resolve] searching msedge.dll's code %s",
      code.IsFromDisk() ? "as the file on disk has it" : "in memory");
  scanner.Scan(code.Text());

  uint16_t unresolvedFeatures = 0;
  std::vector<PlacedEntry> placed;
  for (size_t iEntry = 0; iEntry < probeIds.size(); iEntry++) {
    const signatures::Entry& entry = signatures::kEntries[iEntry];
    const Placement placement =
        PlaceEntry(*image, entry,
                   HitsOfEntry(*image, scanner, probeIds[iEntry]), relation);
    const bool isChanged =
        placement.rva && resolution::NeedsUnchangedBody(relation) &&
        !IsBodyUnchanged(*image, code.Text(), entry.body, placement.anchor);
    const bool isPlaced = placement.rva && !isChanged;
    if (!isPlaced) {
      unresolvedFeatures =
          static_cast<uint16_t>(unresolvedFeatures | entry.features);
      LogUnplaced(entry,
                  isChanged ? resolution::Status::kChanged : placement.status,
                  placement.rva.value_or(0));
      continue;
    }
    placed.push_back({{entry.pinnedRva, *placement.rva}, entry.features});
    const bool isMisplaced = *placement.rva != entry.pinnedRva;
    if (isMisplaced) {
      outcome.misplacedEntries++;
      LogMisplaced(entry, *placement.rva);
    }
  }

  outcome.availableFeatures =
      static_cast<uint16_t>(signatures::kEveryFeature & ~unresolvedFeatures &
                            ~edge155::kFeaturesAwaitingPort);
  outcome.resolvedEntries = placed.size();
  if (isApplying) {
    Apply(placed, outcome.availableFeatures);
  }
  Log("[resolve] %zu of %zu entries placed in %llu ms; features available: "
      "0x%02x; %zu found away from offsets.h",
      outcome.resolvedEntries, outcome.totalEntries,
      static_cast<unsigned long long>(GetTickCount64() - started),
      outcome.availableFeatures, outcome.misplacedEntries);
  return outcome;
}

}  // namespace edgeplus::resolve
