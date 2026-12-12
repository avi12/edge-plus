<#
.SYNOPSIS
  For functions of an old msedge.dll build, list the most similar functions of a new one.
.DESCRIPTION
  A MinHash of each function's instruction shapes (tools/re/lib/signatures/FunctionMatcher.cs),
  for porting `offsets.h` to a build with no PDB. A score near 1 is a near copy; the top hit
  of a function that only had struct offsets moved scores high, one that was reworked or
  inlined scores low. Candidates still need Compare-Function.ps1 and a look at the callers.
.PARAMETER Input
  A text file, one `name<TAB>hexRva` per line (an RVA in the old build).
.PARAMETER Out
  The TSV to write: name, old rva, then the top candidates as `rva:score`.
#>
[CmdletBinding(PositionalBinding = $false)]
param(
    [Parameter(Mandatory)]
    [string] $Queries,
    [Parameter(Mandatory)]
    [string] $Out,
    [string] $OldDll = 'C:\Program Files (x86)\Microsoft\Edge\Application\158.0.4370.61\msedge.dll',
    [string] $NewDll = 'C:\Program Files (x86)\Microsoft\Edge\Application\159.0.4402.55\msedge.dll',
    [int] $Top = 5,
    [string] $Anchors
)

$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'lib/EdgePlus.Signatures.psm1') -Force
Initialize-Signatures

$minimumIndexedSize = 12
$old = [EdgePlus.Re.PeImage]::new((Resolve-Path $OldDll).Path)
$new = [EdgePlus.Re.PeImage]::new((Resolve-Path $NewDll).Path)
$index = [EdgePlus.Re.FunctionMatcher]::IndexAll($new, $minimumIndexedSize)
"indexed $($index.Count) functions of the new build"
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
    $start = [Convert]::ToUInt32(($parts[1] -replace '^0x', ''), 16)
    $function = $old.FunctionStart($start)
    $end = 0
    $isStart = $function -eq $start
    if ($isStart) {
        $end = $old.FunctionEnd($start)
    }
    $fingerprint = [EdgePlus.Re.FunctionFingerprint]::new($old, $start, $end)
    [uint32] $low = 0
    [uint32] $high = [uint32]::MaxValue
    foreach ($pair in $pairs) {
        if ($pair.Old -le $start) { $low = $pair.New }
        if ($pair.Old -gt $start -and $high -eq [uint32]::MaxValue) { $high = $pair.New }
    }
    $nearest = [EdgePlus.Re.FunctionMatcher]::Nearest($index, $fingerprint, $Top, $low, $high)
    $shown = ($nearest | ForEach-Object { '{0:x}:{1:N2}' -f $_.Rva, $_.Score }) -join "`t"
    "{0}`t{1:x}`t{2}b/{3}i`t{4}" -f $parts[0], $start, $fingerprint.Size, $fingerprint.Instructions, $shown
}
$lines | Set-Content -Path $Out -Encoding utf8
$lines | Select-Object -First 3
