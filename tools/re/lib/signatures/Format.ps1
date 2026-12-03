# The text of signatures.g.h's rows, and the check that a table is not stale.
# Dot-sourced by EdgePlus.Signatures.psm1.

function Format-Probe {
    [OutputType([string])]
    param([EdgePlus.Re.PlacedProbe] $Probe)
    if ($null -eq $Probe) {
        return '{"", 0, 0, 0}'
    }
    $located = $Probe.Located
    return '{{"{0}", {1}, {2}, {3}}}' -f $located.Signature.Text(), $Probe.Offset, $located.Ordinal, $located.Total
}

# One row of kEntries, in the field order of signature_table.h's Entry.
function Format-Entry {
    [OutputType([string])]
    param(
        [uint32] $Rva,
        [string] $Kind,
        [int] $Features,
        [uint32] $Size,
        [int] $OperandOffset,
        [int] $OperandExtra,
        [object[]] $Probes,
        [string] $Name,
        [uint32] $TargetSize = 0,
        [string] $TargetPattern = '',
        [int] $DataDelta = 0,
        [Body] $Body = $null,
        [string] $BodyMaskName = ''
    )
    $rendered = [Collections.Generic.List[string]]::new()
    foreach ($probe in @($Probes)) {
        if ($null -ne $probe) {
            $rendered.Add((Format-Probe $probe))
        }
    }
    while ($rendered.Count -lt $script:ProbesPerEntry) {
        $rendered.Add((Format-Probe $null))
    }
    return '    {{0x{0:x}, "{1}", "{2}", {{{{{3}}}}}, {4}, {5}, {6}, {7}, {8}, 0x{9:x2}, EntryKind::{10}, {11}}},' -f
        $Rva, $TargetPattern, $Name, ($rendered -join ', '), (Format-Body $Body $BodyMaskName), $Size,
        $OperandOffset, $TargetSize, $DataDelta, $Features, $Kind, $OperandExtra
}

# A row's Body: {hash, mask, mask count, size, offset, is listed}.
function Format-Body {
    [OutputType([string])]
    param([Body] $Body, [string] $MaskName)
    if ($null -eq $Body) {
        return '{0, nullptr, 0, 0, 0, false}'
    }
    $hasMask = $Body.MaskOffsets.Count -gt 0
    $mask = if ($hasMask) { $MaskName } else { 'nullptr' }
    $listed = if ($Body.IsListed) { 'true' } else { 'false' }
    return '{{0x{0:x16}ULL, {1}, {2}, {3}, {4}, {5}}}' -f $Body.Hash, $mask, $Body.MaskOffsets.Count, $Body.Size,
        $Body.Offset, $listed
}

# The array a row's Body points its mask at.
function Format-BodyMask {
    [OutputType([string])]
    param([Body] $Body, [string] $MaskName)
    $hasMask = $null -ne $Body -and $Body.MaskOffsets.Count -gt 0
    if (-not $hasMask) {
        return $null
    }
    return 'inline constexpr uint32_t {0}[] = {{{1}}};' -f $MaskName, ($Body.MaskOffsets -join ', ')
}

# Whether the table lists exactly the entries (name and value) offsets.h has: a
# table older than offsets.h would leave an address nothing can place.
function Test-SignatureTable {
    [OutputType([bool])]
    param([string] $Offsets, [string] $Table)
    $wanted = [Collections.Generic.HashSet[string]]::new()
    foreach ($entry in Get-OffsetEntries (Read-SourceText $Offsets)) {
        [void]$wanted.Add(('{0} 0x{1:x}' -f $entry.Name, $entry.Rva))
    }
    $found = [Collections.Generic.HashSet[string]]::new()
    foreach ($match in [regex]::Matches((Read-SourceText $Table), $script:TableEntryPattern)) {
        [void]$found.Add(('{0} 0x{1:x}' -f $match.Groups[2].Value, [Convert]::ToUInt32($match.Groups[1].Value, 16)))
    }
    $onlyInTable = [Collections.Generic.HashSet[string]]::new($found)
    $onlyInTable.ExceptWith($wanted)
    $onlyInOffsets = [Collections.Generic.HashSet[string]]::new($wanted)
    $onlyInOffsets.ExceptWith($found)
    [string[]] $stale = @($onlyInTable | Sort-Object) + @($onlyInOffsets | Sort-Object)
    foreach ($line in $stale | Select-Object -First 20) {
        Write-Host "[signatures] $line differs between $Offsets and $Table"
    }
    return $stale.Count -eq 0
}
