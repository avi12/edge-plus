# offsets.h read and rewritten, and the summary and review table. Dot-sourced by
# Port-Offsets.ps1.

function Read-OffsetsSource {
    [OutputType([OffsetsSource])]
    param([string] $Path)
    [string] $resolvedPath = (Resolve-Path $Path).Path
    [string] $text = [IO.File]::ReadAllText($resolvedPath)
    return [OffsetsSource]::new($resolvedPath, $text, $text.IndexOf($rvaSectionMarker), $text.IndexOf($rvaSectionEndMarker))
}

# Every scalar and array entry of the rva and addr namespaces, arrays as name[position].
function Read-Entries {
    [OutputType([Entry])]
    param([string] $Section)
    foreach ($match in [regex]::Matches($Section, $arrayPattern)) {
        [int] $position = 0
        foreach ($hex in [regex]::Matches($match.Groups[3].Value, $hexPattern)) {
            [Entry]@{ Name = "$($match.Groups[2].Value)[$position]"; Value = ConvertFrom-HexLiteral $hex.Value }
            $position++
        }
    }
    foreach ($match in [regex]::Matches($Section, $scalarPattern)) {
        [Entry]@{ Name = $match.Groups[2].Value; Value = ConvertFrom-HexLiteral $match.Groups[5].Value }
    }
}

function Read-Overrides {
    [OutputType([Collections.Generic.Dictionary[string, Placed]])]
    param([string[]] $Specs)
    [Collections.Generic.Dictionary[string, Placed]] $overrides = @{}
    foreach ($spec in $Specs) {
        [string[]] $assignment = $spec -split '=', 2
        [string[]] $parts = $assignment[1] -split ':', 2
        $overrides[$assignment[0]] = [Placed]::new((ConvertFrom-HexLiteral $parts[0]), $methodManual, $confidenceVerified, $parts[1])
    }
    return $overrides
}

function New-Rows {
    [OutputType([Row[]])]
    param(
        [Entry[]] $Entries,
        [Collections.Generic.Dictionary[string, Placed]] $Overrides,
        [EdgePlus.Re.SymbolTable] $Old,
        [EdgePlus.Re.SymbolTable] $New,
        [byte[]] $NewImage,
        [byte[]] $OldImage
    )
    [Collections.Generic.List[Row]] $rows = @()
    foreach ($entry in $Entries) {
        [Placed] $placed = if ($Overrides.ContainsKey($entry.Name)) { $Overrides[$entry.Name] } else { Resolve-Rva $entry.Value $Old $New $NewImage $OldImage }
        [string] $label = ''
        if ($Old.HasSymbolAt($entry.Value)) {
            $label = Get-UndecoratedName $Old $entry.Value
        }
        $rows.Add([Row]@{ Name = $entry.Name; OldRva = $entry.Value; Placed = $placed; Label = $label })
    }
    return $rows.ToArray()
}

function Get-SummaryGroup {
    [OutputType([string])]
    param([Row] $Row)
    [string] $method = if ($Row.Placed.IsResolved()) { $Row.Placed.Method } else { $methodUnresolved }
    return '{0,-12} {1,-7}' -f $method, $Row.Placed.Confidence
}

function Write-Summary {
    param([Row[]] $Rows)
    Write-Host "$($Rows.Count) entries"
    $Rows | Group-Object { Get-SummaryGroup $_ } | Sort-Object Name | ForEach-Object { '  {0} {1}' -f $_.Name, $_.Count }
    foreach ($row in $Rows) {
        if (-not $row.Placed.IsResolved()) {
            Write-Host ('  UNRESOLVED {0} {1}: {2}' -f $row.Name, (Format-Rva $row.OldRva), $row.Placed.Note)
        }
    }
}

function Format-Delta {
    [OutputType([string])]
    param([Row] $Row)
    if (-not $Row.Placed.IsResolved()) {
        return ''
    }
    [int64] $difference = [int64]$Row.Placed.Rva - [int64]$Row.OldRva
    if ($difference -lt 0) {
        return '-' + (Format-Rva (-$difference))
    }
    return '+' + (Format-Rva $difference)
}

function Format-TableLine {
    [OutputType([string])]
    param([Row] $Row)
    [Placed] $placed = $Row.Placed
    [string] $shown = if ($placed.IsResolved()) { Format-Rva $placed.Rva } else { 'UNRESOLVED' }
    [string] $note = if ($placed.Note) { "; $($placed.Note)" } else { '' }
    [string] $detail = ((Limit-Text $Row.Label $tableLabelLimit) + $note).Replace('|', '\|')
    return "| $($Row.Name) | $(Format-Rva $Row.OldRva) | $shown | $(Format-Delta $Row) | $($placed.Method) | $($placed.Confidence) | $detail |"
}

function Write-Table {
    param([Row[]] $Rows, [string] $Path)
    [Collections.Generic.List[string]] $lines = @(
        '| entry | old RVA | new RVA | delta | method | confidence | symbol / note |'
        '|---|---|---|---|---|---|---|'
    )
    foreach ($row in $Rows) {
        $lines.Add((Format-TableLine $row))
    }
    [IO.File]::WriteAllLines($Path, $lines)
}

function Get-RvaMapping {
    [OutputType([Collections.Generic.Dictionary[uint64, uint64]])]
    param([Row[]] $Rows)
    [Collections.Generic.Dictionary[uint64, uint64]] $mapping = @{}
    foreach ($row in $Rows) {
        if ($row.Placed.IsResolved()) {
            $mapping[$row.OldRva] = $row.Placed.Rva
        }
    }
    return $mapping
}

function Convert-ArrayMatch {
    [OutputType([string])]
    param([Text.RegularExpressions.Match] $Match, [Collections.Generic.Dictionary[uint64, uint64]] $Mapping)
    [string] $inner = [regex]::Replace($Match.Groups[3].Value, $hexPattern, {
        param([Text.RegularExpressions.Match] $hex)
        [uint64] $value = ConvertFrom-HexLiteral $hex.Value
        if ($Mapping.ContainsKey($value)) {
            return Format-Rva $Mapping[$value]
        }
        return $hex.Value
    })
    return $Match.Groups[1].Value + $Match.Groups[2].Value + '[] = {' + $inner + '};'
}

function Convert-ScalarMatch {
    [OutputType([string])]
    param([Text.RegularExpressions.Match] $Match, [Collections.Generic.Dictionary[uint64, uint64]] $Mapping)
    [uint64] $value = ConvertFrom-HexLiteral $Match.Groups[5].Value
    if (-not $Mapping.ContainsKey($value)) {
        return $Match.Value
    }
    [int] $digits = [Math]::Max($Match.Groups[5].Value.Length - 2, 0)
    return $Match.Groups[1].Value + $Match.Groups[2].Value + $Match.Groups[3].Value + $Match.Groups[4].Value + '0x' + $Mapping[$value].ToString("x$digits") + $Match.Groups[6].Value
}

# The whole file's text with every placed RVA rewritten in the rva and addr namespaces.
function Get-RewrittenText {
    [OutputType([string])]
    param([OffsetsSource] $Source, [Row[]] $Rows)
    [Collections.Generic.Dictionary[uint64, uint64]] $mapping = Get-RvaMapping $Rows
    [string] $section = [regex]::Replace($Source.Section, $arrayPattern, {
        param([Text.RegularExpressions.Match] $match)
        Convert-ArrayMatch $match $mapping
    })
    $section = [regex]::Replace($section, $scalarPattern, {
        param([Text.RegularExpressions.Match] $match)
        Convert-ScalarMatch $match $mapping
    })
    return $Source.Text.Substring(0, $Source.SectionStart) + $section + $Source.Text.Substring($Source.SectionEnd)
}

function Update-Offsets {
    [OutputType([string])]
    param([OffsetsSource] $Source, [Row[]] $Rows, [bool] $CanLeaveUnresolved)
    [bool] $hasUnresolved = @($Rows | Where-Object { -not $_.Placed.IsResolved() }).Count -gt 0
    if ($hasUnresolved -and -not $CanLeaveUnresolved) {
        throw 'refusing to apply with unresolved entries (use -AllowUnresolved)'
    }
    [string] $rewritten = Get-RewrittenText $Source $Rows
    [IO.File]::WriteAllText($Source.Path, $rewritten, [Text.UTF8Encoding]::new($false))
    Write-Host 'offsets.h rewritten (clang-format it; bump kVersion* and the panel pin by hand)'
    return $rewritten
}

# Old RVAs quoted in comments are not rewritten; list them for a manual fix.
function Show-OldRvaComments {
    param([string] $Text, [EdgePlus.Re.SymbolTable] $Old)
    [int] $lineNumber = 0
    foreach ($line in $Text -split "`n") {
        $lineNumber++
        if (-not $line.Contains('//')) {
            continue
        }
        [string] $comment = $line.Substring($line.IndexOf('//') + 2)
        foreach ($literal in [regex]::Matches($comment, $hexPattern)) {
            [uint64] $value = ConvertFrom-HexLiteral $literal.Value
            $isOldRva = $value -gt $minimumCommentRva -and $Old.HasSymbolAt($value)
            if ($isOldRva) {
                Write-Host ('  comment line {0}: {1} is an old RVA ({2})' -f $lineNumber, $literal.Value, (Limit-Text (Get-UndecoratedName $Old $value) $symbolLabelLimit))
            }
        }
    }
}
