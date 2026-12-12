<#
.SYNOPSIS
  Move addresses inside functions (patch sites, hot stubs) of an old msedge.dll to a new build.
.DESCRIPTION
  For each old RVA: finds the function that contains it (`.pdata`), ranks the new build's
  look-alike functions by instruction-shape MinHash (bounded between known old/new pairs, like
  Match-Functions.ps1), aligns the old function with each of the best few and reads off the
  new instruction aligned with the one at the site. A site whose own instruction matched
  exactly (same shape) in a candidate scoring near 1 is a safe port; anything else is a lead.
.PARAMETER Queries
  A text file, one `name<TAB>hexRva` per line (an RVA in the old build).
.PARAMETER Anchors
  A text file of known `oldRva<TAB>newRva` function pairs, bounding where a match may be.
.PARAMETER Out
  The TSV to write: name, old site, old function, new function, score, new site, exact.
#>
[CmdletBinding(PositionalBinding = $false)]
param(
    [Parameter(Mandatory)]
    [string] $Queries,
    [Parameter(Mandatory)]
    [string] $Out,
    [string] $Anchors,
    [string] $OldDll = 'C:\Program Files (x86)\Microsoft\Edge\Application\158.0.4370.61\msedge.dll',
    [string] $NewDll = 'C:\Program Files (x86)\Microsoft\Edge\Application\159.0.4402.55\msedge.dll',
    [int] $Top = 3
)

$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'lib/EdgePlus.Re.psm1') -Force
Import-Module (Join-Path $PSScriptRoot 'lib/EdgePlus.Signatures.psm1') -Force
Initialize-Signatures

function Get-Shape {
    param([string] $Text)
    return $Text -replace '[0-9A-Fa-f]{16}h', 'T' -replace '1[0-9A-Fa-f]{8}h', 'T'
}

$minimumIndexedSize = 12
$old = [EdgePlus.Re.PeImage]::new((Resolve-Path $OldDll).Path)
$new = [EdgePlus.Re.PeImage]::new((Resolve-Path $NewDll).Path)
$oldImage = Read-MappedImage $OldDll
$newImage = Read-MappedImage $NewDll
$index = [EdgePlus.Re.FunctionMatcher]::IndexAll($new, $minimumIndexedSize)
$pairs = @()
if ($Anchors) {
    $pairs = @(foreach ($row in Get-Content $Anchors) {
        $cells = $row.Trim() -split "`t"
        [pscustomobject]@{ Old = [Convert]::ToUInt32(($cells[0] -replace '^0x', ''), 16); New = [Convert]::ToUInt32(($cells[1] -replace '^0x', ''), 16) }
    }) | Sort-Object Old
}
$lines = foreach ($row in Get-Content $Queries) {
    $parts = $row -split "`t"
    if ($parts.Count -lt 2) {
        continue
    }
    $site = [Convert]::ToUInt32(($parts[1] -replace '^0x', ''), 16)
    $start = $old.FunctionStart($site)
    $end = $old.FunctionEnd($start)
    $fingerprint = [EdgePlus.Re.FunctionFingerprint]::new($old, $start, $end)
    [uint32] $low = 0
    [uint32] $high = [uint32]::MaxValue
    foreach ($pair in $pairs) {
        if ($pair.Old -le $start) { $low = $pair.New }
        if ($pair.Old -gt $start -and $high -eq [uint32]::MaxValue) { $high = $pair.New }
    }
    $oldBody = @(Get-Instructions $oldImage $start ($end - $start))
    $oldShapes = [string[]]@($oldBody | ForEach-Object { Get-Shape $_.Text })
    $siteIndex = -1
    for ($i = 0; $i -lt $oldBody.Count; $i++) {
        if ($oldBody[$i].Rva -le $site) { $siteIndex = $i }
    }
    foreach ($candidate in [EdgePlus.Re.FunctionMatcher]::Nearest($index, $fingerprint, $Top, $low, $high)) {
        $candidateEnd = $new.FunctionEnd($candidate.Rva)
        $newBody = @(Get-Instructions $newImage $candidate.Rva ($candidateEnd - $candidate.Rva))
        $aligned = [EdgePlus.Re.LineDiff]::Align($oldShapes, [string[]]@($newBody | ForEach-Object { Get-Shape $_.Text }))
        $mapped = '-'
        $isExact = $false
        foreach ($pair in $aligned) {
            if ($pair[0] -eq $siteIndex -and $pair[1] -ge 0) {
                $delta = $site - $oldBody[$siteIndex].Rva
                $mapped = '{0:x}' -f ($newBody[$pair[1]].Rva + $delta)
                $isExact = $true
            }
        }
        "{0}`t{1:x}`t{2:x}`t{3:x}`t{4:N2}`t{5}`t{6}" -f $parts[0], $site, $start, $candidate.Rva, $candidate.Score, $mapped, $isExact
    }
}
$lines | Set-Content -Path $Out -Encoding utf8
"{0} rows" -f @($lines).Count
