<#
.SYNOPSIS
  Grow a set of known old->new function pairs through the calls and data references inside them.
.DESCRIPTION
  For each pair, decodes both functions, aligns them instruction by instruction (targets blanked)
  and, where two aligned instructions both call or address something, records that the old target
  became the new one. A pair seen in several places (votes) is almost surely right; the output
  lists every old target with its new candidates, most-voted first, for the caller to check
  against the entries it still needs (Compare-Function.ps1 confirms a function).
.PARAMETER Pairs
  A text file, one `oldRva<TAB>newRva` (hex) per line.
.PARAMETER Out
  The TSV to write: old target, new target, votes, how many candidates the old target had.
#>
[CmdletBinding(PositionalBinding = $false)]
param(
    [Parameter(Mandatory)]
    [string] $Pairs,
    [Parameter(Mandatory)]
    [string] $Out,
    [string] $OldDll = 'C:\Program Files (x86)\Microsoft\Edge\Application\158.0.4370.61\msedge.dll',
    [string] $NewDll = 'C:\Program Files (x86)\Microsoft\Edge\Application\159.0.4402.55\msedge.dll',
    [int] $Max = 4000
)

$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'lib/EdgePlus.Re.psm1') -Force
Import-Module (Join-Path $PSScriptRoot 'lib/EdgePlus.Signatures.psm1') -Force
Initialize-Signatures

function Read-Side {
    param([string] $Dll)
    $pe = [EdgePlus.Re.PeImage]::new((Resolve-Path $Dll).Path)
    return [pscustomobject]@{ Pe = $pe; Image = Read-MappedImage $Dll }
}

function Get-Body {
    param($Side, [uint32] $Start)
    $index = [Array]::BinarySearch($Side.Pe.FunctionStarts, $Start)
    $length = $Max
    if ($index -ge 0) {
        $length = [Math]::Min($Max, $Side.Pe.FunctionEnds[$index] - $Start)
    }
    return , @(Get-Instructions $Side.Image $Start $length)
}

function Get-Shape {
    param([string] $Text)
    return $Text -replace '[0-9A-Fa-f]{16}h', 'T' -replace '1[0-9A-Fa-f]{8}h', 'T'
}

$oldSide = Read-Side $OldDll
$newSide = Read-Side $NewDll
$votes = @{}
foreach ($row in Get-Content $Pairs) {
    $cells = $row.Trim() -split "`t"
    if ($cells.Count -lt 2) {
        continue
    }
    $old = Get-Body $oldSide ([Convert]::ToUInt32(($cells[0] -replace '^0x', ''), 16))
    $new = Get-Body $newSide ([Convert]::ToUInt32(($cells[1] -replace '^0x', ''), 16))
    $aligned = [EdgePlus.Re.LineDiff]::Align(
        [string[]]@($old | ForEach-Object { Get-Shape $_.Text }),
        [string[]]@($new | ForEach-Object { Get-Shape $_.Text }))
    foreach ($pair in $aligned) {
        $isPaired = $pair[0] -ge 0 -and $pair[1] -ge 0
        if (-not $isPaired) {
            continue
        }
        $from = $old[$pair[0]]
        $to = $new[$pair[1]]
        $isTargeted = $null -ne $from.Target -and $null -ne $to.Target
        if (-not $isTargeted) {
            continue
        }
        $key = '{0:x}' -f $from.Target
        if (-not $votes.ContainsKey($key)) {
            $votes[$key] = @{}
        }
        $value = '{0:x}' -f $to.Target
        $votes[$key][$value] = 1 + [int]$votes[$key][$value]
    }
}
$lines = foreach ($key in $votes.Keys) {
    $candidates = $votes[$key].GetEnumerator() | Sort-Object Value -Descending
    foreach ($candidate in $candidates) {
        "{0}`t{1}`t{2}`t{3}" -f $key, $candidate.Key, $candidate.Value, $votes[$key].Count
    }
}
Set-Content $Out $lines
"{0} old targets" -f $votes.Count
