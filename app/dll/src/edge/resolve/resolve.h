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
#include "core/log.h"
#include "edge/resolve/availability.h"
#include "edge/resolve/body.h"
#include "edge/resolve/build_relation.h"
#include "edge/resolve/resolution.h"
#include "edge/resolve/signature.h"
#include "edge/resolve/signatures.g.h"
#include "edge/resolve/translation.h"
#include "edge/resolve/running_image.h"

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

// Where the entry is in this build; `anchor` is where its body's anchor is
// (signature_table.h's Body: the entry itself, or for data the function that
// refers to it).
[[nodiscard]] inline std::optional<uintptr_t> PlaceEntry(
    const Image& image, const signatures::Entry& entry,
    const std::vector<std::vector<uintptr_t>>& hitsPerProbe,
    edge_build::Relation relation, resolution::Status* status,
    uintptr_t* anchor) {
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
  *status = verdict.status;
  const bool isUnresolved = verdict.status != resolution::Status::kResolved;
  if (isUnresolved) {
    return std::nullopt;
  }
  const bool isInside = entry.kind == signatures::EntryKind::kInside;
  if (isInside) {
    *anchor = verdict.rva + entry.operandOffset;
    return *anchor;
  }
  const bool isCallee = entry.kind == signatures::EntryKind::kCallee;
  if (isCallee) {
    const std::optional<uintptr_t> callee =
        CallTargetAt(image, verdict.rva + entry.operandOffset, entry);
    if (!callee) {
      *status = resolution::Status::kRejected;
      return std::nullopt;
    }
    *anchor = *callee;
    return callee;
  }
  const bool isData = entry.kind == signatures::EntryKind::kData;
  *anchor = verdict.rva;
  if (!isData) {
    return verdict.rva;
  }
  const std::optional<uintptr_t> referenced = DataAddressAt(
      image, verdict.rva + entry.operandOffset, entry.operandExtra);
  if (!referenced) {
    *status = resolution::Status::kRejected;
    return std::nullopt;
  }
  return *referenced + static_cast<intptr_t>(entry.dataDelta);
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
  constexpr size_t kNoProbe = ~size_t{0};
  std::vector<std::array<size_t, signatures::kProbesPerEntry>> probeIds;
  for (const signatures::Entry& entry : signatures::kEntries) {
    std::array<size_t, signatures::kProbesPerEntry> ids{};
    ids.fill(kNoProbe);
    for (size_t i = 0; i < entry.probes.size(); i++) {
      if (signatures::IsEmpty(entry.probes[i])) {
        continue;
      }
      std::optional<signature::Pattern> pattern =
          signature::Parse(entry.probes[i].pattern);
      if (pattern) {
        ids[i] = scanner.Add(std::move(*pattern));
      }
    }
    probeIds.push_back(ids);
  }
  const CodeView code(*image, reinterpret_cast<HMODULE>(base));
  Log("[resolve] searching msedge.dll's code %s",
      code.IsFromDisk() ? "as the file on disk has it" : "in memory");
  scanner.Scan(code.Text());

  uint16_t unresolvedFeatures = 0;
  std::vector<std::pair<uintptr_t, uintptr_t>> placed;
  std::vector<uint16_t> placedFeatures;
  for (size_t iIndex = 0; iIndex < std::size(signatures::kEntries); iIndex++) {
    const signatures::Entry& entry = signatures::kEntries[iIndex];
    std::vector<std::vector<uintptr_t>> hitsPerProbe(
        signatures::kProbesPerEntry);
    for (size_t i = 0; i < signatures::kProbesPerEntry; i++) {
      const bool hasProbe = probeIds[iIndex][i] != kNoProbe;
      if (!hasProbe) {
        continue;
      }
      for (const size_t position : scanner.HitsOf(probeIds[iIndex][i])) {
        hitsPerProbe[i].push_back(image->textRva + position);
      }
    }
    resolution::Status status = resolution::Status::kUnsigned;
    uintptr_t anchor = 0;
    std::optional<uintptr_t> rva =
        PlaceEntry(*image, entry, hitsPerProbe, relation, &status, &anchor);
    const bool isUnverified =
        rva && resolution::NeedsUnchangedBody(relation) &&
        !IsBodyUnchanged(*image, code.Text(), entry.body, anchor);
    // Where a changed entry now sits is where a port starts reading.
    uintptr_t changedRva = 0;
    if (isUnverified) {
      status = resolution::Status::kChanged;
      changedRva = *rva;
      rva.reset();
    }
    if (rva) {
      placed.emplace_back(entry.pinnedRva, *rva);
      placedFeatures.push_back(entry.features);
      // Logged on every run: on another build it is the new address a port
      // writes into offsets.h.
      const bool isMisplaced = *rva != entry.pinnedRva;
      if (isMisplaced) {
        outcome.misplacedEntries++;
        Log("[resolve] %s: found at 0x%llx, offsets.h says 0x%llx", entry.name,
            static_cast<unsigned long long>(*rva),
            static_cast<unsigned long long>(entry.pinnedRva));
      }
      continue;
    }
    unresolvedFeatures =
        static_cast<uint16_t>(unresolvedFeatures | entry.features);
    // Every one is logged: the list is what a port has to look at, feature by
    // feature.
    Log("[resolve] %s (rva 0x%llx, features 0x%02x): %s at 0x%llx", entry.name,
        static_cast<unsigned long long>(entry.pinnedRva), entry.features,
        resolution::DescribeStatus(status),
        static_cast<unsigned long long>(changedRva));
  }

  outcome.availableFeatures =
      static_cast<uint16_t>(signatures::kEveryFeature & ~unresolvedFeatures &
                            ~edge155::kFeaturesAwaitingPort);
  outcome.resolvedEntries = placed.size();
  if (isApplying) {
    // An entry stays usable while at least one feature that calls it is
    // available; one only a stood-down feature calls is withdrawn, so a
    // half-installed feature cannot hook it.
    std::vector<edge::translation::Placement> usable;
    for (size_t i = 0; i < placed.size(); i++) {
      const bool isUsed = (placedFeatures[i] & outcome.availableFeatures) != 0;
      if (isUsed) {
        usable.push_back(placed[i]);
      }
    }
    edge::translation::Fill(std::move(usable));
    edge::translation::g_isActive = true;
    availability::g_features = outcome.availableFeatures;
  }
  Log("[resolve] %zu of %zu entries placed in %llu ms; features available: "
      "0x%02x; %zu found away from offsets.h",
      outcome.resolvedEntries, outcome.totalEntries,
      static_cast<unsigned long long>(GetTickCount64() - started),
      outcome.availableFeatures, outcome.misplacedEntries);
  return outcome;
}

}  // namespace edgeplus::resolve
