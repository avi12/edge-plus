<#
.SYNOPSIS
  Port app/dll/src/edge/offsets.h from one msedge.dll build to the next.

.DESCRIPTION
  Needs only the two public PDBs (Export-Symbols.ps1 turns each into a
  "rva size name" listing, cached next to the PDB as <pdb>.tsv). For every RVA in the
  `rva` / `addr` namespaces of offsets.h it

    1. finds the symbol(s) at the old RVA, looks each name up in the new PDB
       (method "symbol", or "symbol+rank" when the name is shared by several symbols);
    2. else (a patch site inside a function) finds the containing old function and
       carries the displacement over (method "func+disp");
    3. checks the result: a function's size must match its old size (or is flagged),
       a func+disp site must land on an instruction boundary of the new image, and
       with -OldDll the opening instructions of both functions must have the same
       mnemonics (a "shape" check).

  Anything it cannot place with confidence is "unresolved" and is left unchanged in
  -Apply mode, but the pin is NOT bumped while any entry is unresolved unless
  -AllowUnresolved is given. Hex literals inside offsets.h comments that name an old
  RVA are listed so they can be fixed by hand.

.PARAMETER OldPdb
  The old build's msedge.dll.pdb.
.PARAMETER NewPdb
  The new build's msedge.dll.pdb.
.PARAMETER NewDll
  The new build's msedge.dll.
.PARAMETER OldDll
  The old build's msedge.dll, if it is still there (adds the shape check).
.PARAMETER Table
  Write the old -> new review table (markdown) to this file.
.PARAMETER Apply
  Rewrite offsets.h in place.
.PARAMETER Override
  "NAME=0xNEW:why": a hand-verified RVA for an entry the PDB cannot place (for example
  a patch site in symbol-less cold code).

.EXAMPLE
  pwsh tools\re\Port-Offsets.ps1 -OldPdb old\msedge.dll.pdb -NewPdb new\msedge.dll.pdb -NewDll "...\msedge.dll" -Table docs\re\port-4314.md
#>
param(
    [string] $Offsets = (Join-Path $PSScriptRoot '..\..\app\dll\src\edge\offsets.h'),
    [Parameter(Mandatory)]
    [string] $OldPdb,
    [Parameter(Mandatory)]
    [string] $NewPdb,
    [Parameter(Mandatory)]
    [string] $NewDll,
    [string] $OldDll,
    [string] $Table,
    [switch] $Apply,
    [switch] $AllowUnresolved,
    [string[]] $Override = @()
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Import-Module (Join-Path $PSScriptRoot 'lib/EdgePlus.Re.psm1') -Force
Initialize-Dbghelp

. (Join-Path $PSScriptRoot 'lib/port/Types.ps1')
. (Join-Path $PSScriptRoot 'lib/port/Resolve.ps1')
. (Join-Path $PSScriptRoot 'lib/port/OffsetsFile.ps1')

# --- main ----------------------------------------------------------------------

[OffsetsSource] $source = Read-OffsetsSource $Offsets
[EdgePlus.Re.SymbolTable] $old = Import-Symbols $OldPdb
[EdgePlus.Re.SymbolTable] $new = Import-Symbols $NewPdb
[byte[]] $newImage = Read-MappedImage $NewDll
[byte[]] $oldImage = if ($OldDll -and (Test-Path $OldDll)) { Read-MappedImage $OldDll } else { $null }

[Row[]] $rows = New-Rows @(Read-Entries $source.Section) (Read-Overrides $Override) $old $new $newImage $oldImage
Write-Summary $rows

if ($Table) {
    Write-Table $rows $Table
}

[string] $finalText = $source.Text
if ($Apply) {
    $finalText = Update-Offsets $source $rows $AllowUnresolved.IsPresent
}

Show-OldRvaComments $finalText $old
