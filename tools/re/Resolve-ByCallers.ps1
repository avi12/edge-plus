<#
.SYNOPSIS
  Find an old function in a new build from where its callers moved.
.DESCRIPTION
  For each `name<TAB>hexRva` (old build), lists the callers in the old build (Find-References),
  carries each call site to the new build with Map-Sites.ps1 (the enclosing function matched,
  the bodies aligned) and reads the call target there. Callers that agree vote for the same
  new RVA. Run Compare-Function.ps1 on the winner to confirm.
.PARAMETER Queries
  A text file, one `name<TAB>hexRva` per line (an RVA in the old build).
.PARAMETER Anchors
  A text file of known `oldRva<TAB>newRva` function pairs.
.PARAMETER Out
  The TSV to write: name, old rva, new rva, votes, callers tried.
#>
[CmdletBinding(PositionalBinding = $false)]
param(
    [Parameter(Mandatory)]
    [string] $Queries,
    [Parameter(Mandatory)]
    [string] $Anchors,
    [Parameter(Mandatory)]
    [string] $Out,
    [string] $OldDll = 'C:\Program Files (x86)\Microsoft\Edge\Application\158.0.4370.61\msedge.dll',
    [string] $NewDll = 'C:\Program Files (x86)\Microsoft\Edge\Application\159.0.4402.55\msedge.dll',
    [int] $MaxCallers = 12
)

$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'lib/EdgePlus.Re.psm1') -Force
$scratch = Join-Path ([IO.Path]::GetTempPath()) ('resolve-callers-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory $scratch | Out-Null
try {
    $siteQueries = Join-Path $scratch 'sites.tsv'
    $owners = @{}
    $callerRows = foreach ($row in Get-Content $Queries) {
        $parts = $row -split "`t"
        if ($parts.Count -lt 2) {
            continue
        }
        $text = & (Join-Path $PSScriptRoot 'Find-References.ps1') $parts[1] -Dll $OldDll -Kind Call
        $sites = @($text | Where-Object { $_ -match '^\s+site ([0-9a-f]+)' } | ForEach-Object { $Matches[1] }) | Select-Object -First $MaxCallers
        foreach ($site in $sites) {
            $label = '{0}@{1}' -f $parts[0], $site
            $owners[$label] = $parts
            "{0}`t{1}" -f $label, $site
        }
    }
    Set-Content $siteQueries $callerRows
    $mapped = Join-Path $scratch 'mapped.tsv'
    & (Join-Path $PSScriptRoot 'Map-Sites.ps1') -Queries $siteQueries -Anchors $Anchors -Out $mapped -OldDll $OldDll -NewDll $NewDll -Top 1 | Out-Null
    $image = Read-MappedImage $NewDll
    $votes = @{}
    foreach ($row in Get-Content $mapped) {
        $cells = $row -split "`t"
        $isConfident = [double]$cells[4] -ge 0.9 -and $cells[5] -ne '-'
        if (-not $isConfident) {
            continue
        }
        $instruction = Get-Instructions $image ([Convert]::ToUInt32($cells[5], 16)) 15 | Select-Object -First 1
        $isCall = $instruction -and $instruction.Mnemonic -in 'call', 'jmp' -and $null -ne $instruction.Target
        if (-not $isCall) {
            continue
        }
        $name = $cells[0] -replace '@.*$', ''
        if (-not $votes.ContainsKey($name)) {
            $votes[$name] = @{}
        }
        $target = '{0:x}' -f $instruction.Target
        $votes[$name][$target] = 1 + [int]$votes[$name][$target]
    }
    $lines = foreach ($row in Get-Content $Queries) {
        $parts = $row -split "`t"
        if ($parts.Count -lt 2 -or -not $votes.ContainsKey($parts[0])) {
            continue
        }
        foreach ($candidate in ($votes[$parts[0]].GetEnumerator() | Sort-Object Value -Descending)) {
            "{0}`t{1}`t{2}`t{3}" -f $parts[0], $parts[1], $candidate.Key, $candidate.Value
        }
    }
    Set-Content $Out $lines
    "{0} functions placed" -f $votes.Count
} finally {
    Remove-Item $scratch -Recurse -Force
}
