<#
.SYNOPSIS
  Diff one function between two msedge.dll builds, instruction by instruction.
.DESCRIPTION
  Decodes the function at -OldRva in -OldDll and at -NewRva in -NewDll (the whole function per
  .pdata, at most -Max bytes), blanks call/jump/RIP targets, and prints only the instructions
  that differ, so a moved struct offset, vtable slot or immediate stands out. Same instruction
  count and no diff lines means the same function.
.PARAMETER OldRva
  Hex RVA in the old build.
.PARAMETER NewRva
  Hex RVA in the new build.
#>
[CmdletBinding(PositionalBinding = $false)]
param(
    [Parameter(Mandatory, Position = 0)]
    [string] $OldRva,
    [Parameter(Mandatory, Position = 1)]
    [string] $NewRva,
    [string] $OldDll = 'C:\Program Files (x86)\Microsoft\Edge\Application\158.0.4370.61\msedge.dll',
    [string] $NewDll = 'C:\Program Files (x86)\Microsoft\Edge\Application\159.0.4402.55\msedge.dll',
    [int] $Max = 1500
)

$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'lib/EdgePlus.Re.psm1') -Force
Import-Module (Join-Path $PSScriptRoot 'lib/EdgePlus.Signatures.psm1') -Force
Initialize-Signatures

function Get-Body {
    param([string] $Dll, [string] $Text)
    $start = [Convert]::ToUInt32(($Text -replace '^0x', ''), 16)
    $pe = [EdgePlus.Re.PeImage]::new((Resolve-Path $Dll).Path)
    $index = [Array]::BinarySearch($pe.FunctionStarts, $start)
    $length = $Max
    if ($index -ge 0) {
        $length = [Math]::Min($Max, $pe.FunctionEnds[$index] - $start)
    }
    $image = Read-MappedImage $Dll
    $lines = foreach ($instruction in Get-Instructions $image $start $length) {
        $shown = $instruction.Text -replace '[0-9A-Fa-f]{16}h', 'T' -replace '1[0-9A-Fa-f]{8}h', 'T'
        [pscustomobject]@{ Rva = $instruction.Rva; Text = $shown; Raw = $instruction.Text }
    }
    return , @($lines)
}

$old = Get-Body $OldDll $OldRva
$new = Get-Body $NewDll $NewRva
if (-not ('EdgePlus.Re.LineDiff' -as [type])) {
    Add-Type -TypeDefinition @'
namespace EdgePlus.Re {
  public static class LineDiff {
    // Pairs (oldIndex, newIndex) of the longest common subsequence; -1 marks a gap.
    public static System.Collections.Generic.List<int[]> Align(string[] a, string[] b) {
      int n = a.Length, m = b.Length;
      var table = new int[n + 1, m + 1];
      for (int i = n - 1; i >= 0; i--) {
        for (int j = m - 1; j >= 0; j--) {
          table[i, j] = a[i] == b[j] ? table[i + 1, j + 1] + 1 : System.Math.Max(table[i + 1, j], table[i, j + 1]);
        }
      }
      var pairs = new System.Collections.Generic.List<int[]>();
      int x = 0, y = 0;
      while (x < n || y < m) {
        if (x < n && y < m && a[x] == b[y]) { pairs.Add(new[] { x, y }); x++; y++; }
        else if (y >= m || (x < n && table[x + 1, y] >= table[x, y + 1])) { pairs.Add(new[] { x, -1 }); x++; }
        else { pairs.Add(new[] { -1, y }); y++; }
      }
      return pairs;
    }
  }
}
'@
}
"old {0} instructions, new {1} instructions" -f $old.Count, $new.Count
$pairs = [EdgePlus.Re.LineDiff]::Align([string[]]($old | ForEach-Object Text), [string[]]($new | ForEach-Object Text))
$shownLines = 0
foreach ($pair in $pairs) {
    if ($pair[0] -ge 0 -and $pair[1] -ge 0) {
        continue
    }
    $shownLines++
    if ($shownLines -le 80) {
        if ($pair[0] -ge 0) {
            '- {0:x} {1}' -f $old[$pair[0]].Rva, $old[$pair[0]].Raw
        } else {
            '+ {0:x} {1}' -f $new[$pair[1]].Rva, $new[$pair[1]].Raw
        }
    }
}
if ($shownLines -eq 0) {
    'identical but for relocations'
} elseif ($shownLines -gt 80) {
    "... $shownLines differing instructions in all"
}
