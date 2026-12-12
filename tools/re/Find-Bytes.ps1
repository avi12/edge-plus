<#
.SYNOPSIS
  Find a byte pattern (with ?? wildcards) in an msedge.dll's mapped sections.
.DESCRIPTION
  For a constant, a string's bytes or an instruction shape that identifies a function in a
  build with no PDB. Each hit shows its RVA and the function around it (per .pdata).
.PARAMETER Pattern
  Hex bytes separated by spaces, `??` for any byte: "41 83 f8 02 ?? ??".
.PARAMETER Dll
  The msedge.dll to scan; the highest installed build by default (MSEDGE_DLL overrides).
.PARAMETER Max
  Stop after this many hits.
#>
[CmdletBinding(PositionalBinding = $false)]
param(
    [Parameter(Mandatory, Position = 0)]
    [string] $Pattern,
    [string] $Dll,
    [int] $Max = 50
)

$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'lib/EdgePlus.Re.psm1') -Force
Import-Module (Join-Path $PSScriptRoot 'lib/EdgePlus.Signatures.psm1') -Force
Initialize-Signatures

if (-not ('EdgePlus.Re.BytePatternSearch' -as [type])) {
    Add-Type -TypeDefinition @'
namespace EdgePlus.Re {
  public static class BytePatternSearch {
    public static System.Collections.Generic.List<int> Search(byte[] image, byte[] pattern, bool[] isWild, int max) {
      var hits = new System.Collections.Generic.List<int>();
      int first = 0;
      while (first < pattern.Length && isWild[first]) {
        first++;
      }
      if (first == pattern.Length) {
        return hits;
      }
      byte anchor = pattern[first];
      for (int at = first; at <= image.Length - (pattern.Length - first) && hits.Count < max; at++) {
        if (image[at] != anchor) {
          continue;
        }
        int start = at - first;
        if (start < 0) {
          continue;
        }
        bool isMatch = true;
        for (int i = 0; i < pattern.Length; i++) {
          if (!isWild[i] && image[start + i] != pattern[i]) {
            isMatch = false;
            break;
          }
        }
        if (isMatch) {
          hits.Add(start);
        }
      }
      return hits;
    }
  }
}
'@
}

if (-not $Dll) {
    $Dll = Get-EdgeDll
}
$image = Read-MappedImage $Dll
$peImage = [EdgePlus.Re.PeImage]::new((Resolve-Path $Dll).Path)
$tokens = $Pattern -split '\s+' | Where-Object { $_ }
$bytes = [byte[]]::new($tokens.Count)
$isWild = [bool[]]::new($tokens.Count)
for ($i = 0; $i -lt $tokens.Count; $i++) {
    if ($tokens[$i] -eq '??') {
        $isWild[$i] = $true
    } else {
        $bytes[$i] = [Convert]::ToByte($tokens[$i], 16)
    }
}
foreach ($at in [EdgePlus.Re.BytePatternSearch]::Search($image, $bytes, $isWild, $Max)) {
    $index = [Array]::BinarySearch($peImage.FunctionStarts, [uint32]$at)
    if ($index -lt 0) {
        $index = -$index - 2
    }
    $owner = if ($index -ge 0) { '{0:x}' -f $peImage.FunctionStarts[$index] } else { '-' }
    '  hit {0:x}  function {1}' -f $at, $owner
}
