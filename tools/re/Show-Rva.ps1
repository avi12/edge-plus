<#
.SYNOPSIS
  Disassemble code at raw RVAs of an msedge.dll, with no PDB (a build that has none yet).
.DESCRIPTION
  Calls, jumps and RIP-relative operands show their target RVA; a target that holds a
  C string shows it. -Dll defaults to the highest installed build (MSEDGE_DLL overrides).
.PARAMETER Rva
  The RVAs to read, hex without 0x.
.PARAMETER Dll
  The msedge.dll to read.
.PARAMETER Size
  How many bytes to read at each RVA.
#>
[CmdletBinding(PositionalBinding = $false)]
param(
    [Parameter(Mandatory, Position = 0, ValueFromRemainingArguments)]
    [string[]] $Rva,
    [string] $Dll,
    [int] $Size = 160
)

$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'lib/EdgePlus.Re.psm1') -Force

if (-not $Dll) {
    $Dll = Get-EdgeDll
}
$image = Read-MappedImage $Dll
$minimumStringLength = 4
$maximumStringLength = 60

function Get-CString {
    param([uint64] $At)
    if ($At -ge $image.Length) {
        return $null
    }
    $end = $At
    while ($end -lt $image.Length -and $end - $At -lt $maximumStringLength -and $image[$end] -ge 0x20 -and $image[$end] -lt 0x7f) {
        $end++
    }
    $isString = $end - $At -ge $minimumStringLength -and $end -lt $image.Length -and $image[$end] -eq 0
    if ($isString) {
        return [Text.Encoding]::ASCII.GetString($image, [int]$At, [int]($end - $At))
    }
    return $null
}

foreach ($text in $Rva) {
    $start = [Convert]::ToUInt64(($text -replace '^0x', ''), 16)
    "`n### rva {0:x}  ({1})" -f $start, (Split-Path (Split-Path $Dll) -Leaf)
    foreach ($instruction in Get-Instructions $image $start $Size) {
        $note = ''
        if ($null -ne $instruction.Target) {
            $note = ' ; -> {0:x}' -f $instruction.Target
            $string = Get-CString $instruction.Target
            if ($string) {
                $note += " `"$string`""
            }
        }
        '  {0:x}: {1}{2}' -f $instruction.Rva, $instruction.Text, $note
    }
}
