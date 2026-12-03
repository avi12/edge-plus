# The signature table's rules, shared by New-SignatureTable.ps1 (which writes
# app/dll/src/edge/resolve/signatures.g.h) and Measure-Signatures.ps1: which offsets.h entries
# there are, which features use each, and how an entry's probes are chosen. The byte
# work (the image, masking, scanning, references) is signatures/*.cs.

Set-StrictMode -Version Latest
Import-Module (Join-Path $PSScriptRoot 'EdgePlus.Re.psm1')

[string] $script:EntryPattern = 'inline constexpr uintptr_t\s+(\w+)(\[\])?\s*=\s*(?:kImageBase\s*\+\s*)?(0x[0-9a-fA-F]+|\{[^}]*\})\s*;'
[string] $script:HexPattern = '0x[0-9a-fA-F]+'
# The `// --- title` banner of offsets.h: the title stops at a parenthesis or the
# closing dashes.
[string] $script:BannerPattern = '(?m)^// --- (.*?)(?: \(.*)?(?: ---)?$'
[string] $script:FeatureBitPattern = 'kFeatureBit(\w+)\s*=\s*(\d+);'
[string] $script:TableEntryPattern = '(?m)^\s*\{0x([0-9a-f]+), "[^"]*", "([^"]+)", \{\{'
[string] $script:ArrayIndexSuffix = '\[\d+\]$'
[string] $script:RvaNamespaceStart = 'namespace rva {'
[string] $script:RvaNamespaceEnd = 'namespace off {'

[int] $script:DefaultMaximumLength = 256
[int] $script:SiteMaximumLength = 64
[int] $script:MaximumTies = 8
[int] $script:ProbesPerEntry = 4
[int] $script:SecondWindowLength = 64
[int] $script:SecondWindowMinimumTail = 16
[int] $script:SecondWindowFarLimit = 1024
# Bytes decoded past the far window, so the instruction there is whole.
[int] $script:SecondWindowSlack = 64
[int] $script:TargetPatternLength = 12
# Data laid out this close to other data is taken to move with it; the step is the
# alignment of the objects (pointers, VectorIcons).
[int] $script:NeighbourReach = 0x100
[int] $script:NeighbourStep = 8

enum EntryKind {
    Function   # the exact start of a function the exception table lists
    Site       # inside code: a patch site or a cold-code address
    Data       # outside code: a vtable, a global, a table
}

class OffsetEntry {
    [string] $Name
    [uint32] $Rva
    [string] $Section
}

# Dot-sourced after the types above, which their declarations name.
. (Join-Path $PSScriptRoot 'signatures/Features.ps1')
. (Join-Path $PSScriptRoot 'signatures/Matching.ps1')
. (Join-Path $PSScriptRoot 'signatures/Format.ps1')

# The byte work, compiled once against the Iced decoder.
function Initialize-Signatures {
    [OutputType([void])]
    param()
    if ('EdgePlus.Re.SignatureScanner' -as [type]) {
        return
    }
    Initialize-Iced
    # Naming any reference drops Add-Type's defaults, so the framework's are named too.
    [string[]] $references = @(
        [Iced.Intel.Decoder].Assembly.Location
        'netstandard', 'System.Runtime', 'System.Collections', 'System.Memory', 'System.Runtime.Extensions'
    )
    [string[]] $sources = (Get-ChildItem (Join-Path $PSScriptRoot 'signatures') -Filter '*.cs').FullName
    Add-Type -Path $sources -ReferencedAssemblies $references
}

# A source file as Python's text mode reads it: CRLF folded to LF, so positions and
# `$` match the same way on either checkout.
function Read-SourceText {
    [OutputType([string])]
    param([string] $Path)
    return [IO.File]::ReadAllText($Path).Replace("`r`n", "`n")
}


# Every scalar and array element of offsets.h's `rva` namespace, with the banner it
# sits under.
function Get-OffsetEntries {
    [OutputType([OffsetEntry])]
    param([string] $Text)
    $start = $Text.IndexOf($script:RvaNamespaceStart)
    $end = $Text.IndexOf($script:RvaNamespaceEnd)
    $banners = [regex]::Matches($Text, $script:BannerPattern)
    $regex = [regex]::new($script:EntryPattern)
    $match = $regex.Match($Text, $start, $end - $start)
    while ($match.Success) {
        [string] $section = $null
        foreach ($banner in $banners) {
            $isBefore = $banner.Index + $banner.Length -le $match.Index
            if (-not $isBefore) {
                break
            }
            $section = $banner.Groups[1].Value.Trim()
        }
        $name = $match.Groups[1].Value
        $value = $match.Groups[3].Value
        if ($match.Groups[2].Success) {
            $position = 0
            foreach ($element in [regex]::Matches($value, $script:HexPattern)) {
                [OffsetEntry]@{ Name = "$name[$position]"; Rva = [Convert]::ToUInt32($element.Value, 16); Section = $section }
                $position++
            }
        } else {
            [OffsetEntry]@{ Name = $name; Rva = [Convert]::ToUInt32($value, 16); Section = $section }
        }
        $match = $match.NextMatch()
    }
}


function Get-EntryKind {
    [OutputType([EntryKind])]
    param([EdgePlus.Re.PeImage] $Image, [uint32] $Rva)
    if ($Image.FunctionStartSet.Contains($Rva)) {
        return [EntryKind]::Function
    }
    if ($Image.IsCode($Rva)) {
        return [EntryKind]::Site
    }
    return [EntryKind]::Data
}

Export-ModuleMember -Function Initialize-Signatures, Read-SourceText, Get-FeatureBits, Get-OffsetEntries,
    Get-EntryFeatures, Get-EntryKind, Find-Signature, Find-SecondWindow, Get-Probes, Get-TargetPattern,
    Find-DataHost, Find-CalleeHost, Format-Entry, Test-SignatureTable, Get-Body, Get-ContainingBody,
    Format-BodyMask, Get-UsageFeatures
Export-ModuleMember -Variable NeighbourReach, NeighbourStep, DefaultMaximumLength, SiteMaximumLength
