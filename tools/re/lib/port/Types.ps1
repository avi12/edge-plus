# Port-Offsets.ps1's constants and the shapes it passes around. Dot-sourced by it.

[uint64] $shapeBytes = 96
[int] $shapeLength = 12
[int] $symbolLabelLimit = 60
[int] $ownerLabelLimit = 50
[int] $tableLabelLimit = 90
[int] $instructionSlack = 16
[uint64] $minimumCommentRva = 0x10000
[string] $scalarPattern = '(?s)(inline constexpr uintptr_t\s+)(\w+)(\s*(?:\[\])?\s*=\s*)((?:kImageBase\s*\+\s*)?)(0x[0-9a-fA-F]+)(;)'
[string] $arrayPattern = '(?s)(inline constexpr uintptr_t\s+)(\w+)\[\]\s*=\s*\{([^}]*)\};'
[string] $hexPattern = '0x[0-9a-fA-F]+'
[string] $rvaSectionMarker = 'namespace rva {'
[string] $rvaSectionEndMarker = 'namespace off {'

[string] $methodSymbol = 'symbol'
[string] $methodSymbolSize = 'symbol+size'
[string] $methodSymbolRank = 'symbol+rank'
[string] $methodFunctionDisplacement = 'func+disp'
[string] $methodManual = 'manual'
[string] $methodNone = 'none'
[string] $methodUnresolved = 'unresolved'
[string] $confidenceHigh = 'high'
[string] $confidenceMedium = 'medium'
[string] $confidenceLow = 'low'
[string] $confidenceNone = 'none'
[string] $confidenceVerified = 'verified'

class Entry {
    [string] $Name
    [uint64] $Value
}

class Vote {
    [uint64] $Candidate
    [string] $Kind
    [bool] $IsSameSize
    [int] $Count

    Vote([uint64] $candidate, [string] $kind, [bool] $isSameSize) {
        $this.Candidate = $candidate
        $this.Kind = $kind
        $this.IsSameSize = $isSameSize
    }
}

class Placed {
    [Nullable[uint64]] $Rva
    [string] $Method
    [string] $Confidence
    [string] $Note

    Placed([Nullable[uint64]] $rva, [string] $method, [string] $confidence, [string] $note) {
        $this.Rva = $rva
        $this.Method = $method
        $this.Confidence = $confidence
        $this.Note = $note
    }

    [bool] IsResolved() {
        return $null -ne $this.Rva
    }
}

class Row {
    [string] $Name
    [uint64] $OldRva
    [Placed] $Placed
    [string] $Label
}

class OffsetsSource {
    [string] $Path
    [string] $Text
    [int] $SectionStart
    [int] $SectionEnd
    [string] $Section

    OffsetsSource([string] $path, [string] $text, [int] $sectionStart, [int] $sectionEnd) {
        $this.Path = $path
        $this.Text = $text
        $this.SectionStart = $sectionStart
        $this.SectionEnd = $sectionEnd
        $this.Section = $text.Substring($sectionStart, $sectionEnd - $sectionStart)
    }
}
