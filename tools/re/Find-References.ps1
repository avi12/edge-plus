<#
.SYNOPSIS
  Who calls an RVA, or reads a datum at it, in an msedge.dll with no PDB.
.DESCRIPTION
  Scans .text for `call`/`jmp rel32` landing on each RVA (-Kind Call) or for RIP-relative
  operands addressing it (-Kind Rip), and names the function (per .pdata) around each hit.
  A scan of the whole image is about 10 s, so give every RVA of a question in one run.
.PARAMETER Rva
  The target RVAs, hex without 0x.
.PARAMETER Kind
  Call (call/jmp rel32) or Rip (RIP-relative memory operand).
.PARAMETER Dll
  The msedge.dll to scan; the highest installed build by default (MSEDGE_DLL overrides).
#>
[CmdletBinding(PositionalBinding = $false)]
param(
    [Parameter(Mandatory, Position = 0, ValueFromRemainingArguments)]
    [string[]] $Rva,
    [ValidateSet('Call', 'Rip')]
    [string] $Kind = 'Call',
    [string] $Dll
)

$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'lib/EdgePlus.Re.psm1') -Force
Import-Module (Join-Path $PSScriptRoot 'lib/EdgePlus.Signatures.psm1') -Force
Initialize-Signatures

if (-not $Dll) {
    $Dll = Get-EdgeDll
}
$image = [EdgePlus.Re.PeImage]::new((Resolve-Path $Dll).Path)
$targets = [System.Collections.Generic.HashSet[uint32]]::new()
foreach ($text in $Rva) {
    [void]$targets.Add([Convert]::ToUInt32(($text -replace '^0x', ''), 16))
}

function Find-Function {
    param([uint32] $At)
    $index = [Array]::BinarySearch($image.FunctionStarts, $At)
    if ($index -lt 0) {
        $index = -$index - 2
    }
    if ($index -lt 0) {
        return $null
    }
    return $image.FunctionStarts[$index]
}

if ($Kind -eq 'Call') {
    $found = [EdgePlus.Re.CodeReferences]::CallReferences($image, $targets)
} else {
    $found = [EdgePlus.Re.CodeReferences]::RipReferences($image, $targets)
}
foreach ($target in ($found.Keys | Sort-Object)) {
    "`n### {0:x} ({1} hits)" -f $target, $found[$target].Count
    foreach ($hit in $found[$target]) {
        $site = if ($Kind -eq 'Call') { $hit } else { $hit.DisplacementRva }
        $owner = Find-Function $site
        # The opcode is one byte before a call's displacement.
        $at = if ($Kind -eq 'Call') { $site - 1 } else { $site }
        '  site {0:x}  in function {1:x}' -f $at, $owner
    }
}
foreach ($target in $targets) {
    if (-not $found.ContainsKey($target)) {
        "`n### {0:x}: no references" -f $target
    }
}
