# Where an old RVA is in the new build: by symbol, or by its place inside a
# function, each vote with a confidence. Dot-sourced by Port-Offsets.ps1.

function ConvertFrom-HexLiteral {
    [OutputType([uint64])]
    param([string] $Literal)
    return [Convert]::ToUInt64($Literal.Substring(2), 16)
}

function Format-Rva {
    [OutputType([string])]
    param([uint64] $Rva)
    return '0x{0:x}' -f $Rva
}

function Limit-Text {
    [OutputType([string])]
    param([string] $Text, [int] $Length)
    return $Text.Substring(0, [Math]::Min($Length, $Text.Length))
}

function Import-Symbols {
    [OutputType([EdgePlus.Re.SymbolTable])]
    param([string] $Pdb)
    [string] $tsv = "$Pdb.tsv"
    if (-not (Test-Path $tsv)) {
        & (Join-Path $PSScriptRoot '../../Export-Symbols.ps1') -Pdb $Pdb -Out $tsv
    }
    return [EdgePlus.Re.SymbolTable]::new($tsv)
}

function Get-UndecoratedName {
    [OutputType([string])]
    param([EdgePlus.Re.SymbolTable] $Symbols, [uint64] $Rva)
    return [EdgePlus.Re.Dbghelp]::Undecorate($Symbols.StartingAt($Rva)[0].Name)
}

function Get-InstructionStarts {
    [OutputType([uint64[]])]
    param([byte[]] $Image, [uint64] $Start, [int] $Length)
    return [uint64[]]@(Get-Instructions $Image $Start $Length | ForEach-Object { $_.Rva })
}

function Get-Shape {
    [OutputType([string])]
    param([byte[]] $Image, [uint64] $Start)
    [string[]] $mnemonics = @(Get-Instructions $Image $Start $shapeBytes | Select-Object -First $shapeLength | ForEach-Object { $_.Mnemonic })
    return $mnemonics -join ' '
}

function Get-RankInGroup {
    [OutputType([int])]
    param($Group, [uint64] $Rva, [uint64] $Size)
    [int] $rank = 0
    for ([int] $i = 0; $i -lt $Group.Count; $i++) {
        [bool] $isSameSymbol = $Group[$i].Rva -eq $Rva -and $Group[$i].Size -eq $Size
        if ($isSameSymbol) {
            $rank = $i
        }
    }
    return $rank
}

# One name's vote for where the old RVA moved to, or $null (with the reason in $Notes).
function Get-SymbolVote {
    [OutputType([Vote])]
    param(
        [EdgePlus.Re.NamedSize] $Symbol,
        [uint64] $OldRva,
        [EdgePlus.Re.SymbolTable] $Old,
        [EdgePlus.Re.SymbolTable] $New,
        [Collections.Generic.List[string]] $Notes
    )
    [uint64] $size = $Symbol.Size
    [string] $label = Limit-Text $Symbol.Name $symbolLabelLimit
    $oldGroup = $Old.WithName($Symbol.Name)
    $newGroup = $New.WithName($Symbol.Name)
    if ($newGroup.Count -eq 0) {
        $Notes.Add("${label}: gone")
        return $null
    }
    $isUnique = $oldGroup.Count -eq 1 -and $newGroup.Count -eq 1
    if ($isUnique) {
        return [Vote]::new($newGroup[0].Rva, $methodSymbol, ($size -eq $newGroup[0].Size))
    }
    $sameSizeOld = @($oldGroup | Where-Object { $_.Size -eq $size })
    $sameSizeNew = @($newGroup | Where-Object { $_.Size -eq $size })
    # An overloaded or folded name: its size picks the same function.
    $isPickedBySize = $sameSizeOld.Count -eq 1 -and $sameSizeNew.Count -eq 1 -and $size -ne 0
    if ($isPickedBySize) {
        return [Vote]::new($sameSizeNew[0].Rva, $methodSymbolSize, $true)
    }
    if ($oldGroup.Count -ne $newGroup.Count) {
        $Notes.Add("${label}: $($oldGroup.Count) before, $($newGroup.Count) now")
        return $null
    }
    [int] $rank = Get-RankInGroup $oldGroup $OldRva $size
    return [Vote]::new($newGroup[$rank].Rva, $methodSymbolRank, ($size -eq $newGroup[$rank].Size))
}

function Add-Vote {
    param([Collections.Generic.List[Vote]] $Votes, [Vote] $Vote)
    [Vote] $known = $Votes | Where-Object { $_.Candidate -eq $Vote.Candidate -and $_.Kind -eq $Vote.Kind -and $_.IsSameSize -eq $Vote.IsSameSize } | Select-Object -First 1
    if ($known) {
        $known.Count++
        return
    }
    $Vote.Count = 1
    $Votes.Add($Vote)
}

function Get-SymbolVotes {
    [OutputType([Vote[]])]
    param(
        $Names,
        [uint64] $OldRva,
        [EdgePlus.Re.SymbolTable] $Old,
        [EdgePlus.Re.SymbolTable] $New,
        [Collections.Generic.List[string]] $Notes
    )
    [Collections.Generic.List[Vote]] $votes = @()
    foreach ($symbol in $Names) {
        [Vote] $vote = Get-SymbolVote $symbol $OldRva $Old $New $Notes
        if ($vote) {
            Add-Vote $votes $vote
        }
    }
    return $votes.ToArray()
}

function Get-VoteConfidence {
    [OutputType([string])]
    param([Vote] $Best, [Collections.Generic.List[string]] $Notes)
    $isExactSymbol = $Best.Kind -in $methodSymbol, $methodSymbolSize
    if ($isExactSymbol -and $Best.IsSameSize) {
        return $confidenceHigh
    }
    if ($Best.Kind -eq $methodSymbol) {
        $Notes.Add('size changed')
        return $confidenceMedium
    }
    if ($Best.IsSameSize) {
        return $confidenceMedium
    }
    return $confidenceLow
}

# The name still exists but the body grew or shrank, or its opening instructions
# changed: the code a hook or a struct offset was reversed from has changed.
function Resolve-BySymbol {
    [OutputType([Placed])]
    param(
        [Vote[]] $Votes,
        $Names,
        [uint64] $OldRva,
        [EdgePlus.Re.SymbolTable] $New,
        [byte[]] $NewImage,
        [byte[]] $OldImage,
        [Collections.Generic.List[string]] $Notes
    )
    [Vote] $best = $Votes | Sort-Object -Property Count -Descending -Stable | Select-Object -First 1
    [uint64[]] $candidates = @($Votes | ForEach-Object { $_.Candidate } | Sort-Object -Unique)
    if ($candidates.Count -ne 1) {
        return [Placed]::new($null, $best.Kind, $confidenceNone, 'names disagree: ' + (($candidates | ForEach-Object { Format-Rva $_ }) -join ', '))
    }
    [string] $confidence = Get-VoteConfidence $best $Notes
    [uint64] $oldExtent = ($Names | ForEach-Object { $_.Size } | Measure-Object -Maximum).Maximum
    [uint64] $newExtent = $New.Extent($best.Candidate)
    $hasChangedExtent = $oldExtent -ne 0 -and $newExtent -ne 0 -and $oldExtent -ne $newExtent
    if ($hasChangedExtent) {
        $confidence = $confidenceLow
        $Notes.Add("size $oldExtent->$newExtent")
    }
    [bool] $canCompareShape = $OldImage -and $NewImage -and $Names[0].Size -ne 0
    $hasChangedShape = $canCompareShape -and (Get-Shape $OldImage $OldRva) -ne (Get-Shape $NewImage $best.Candidate)
    if ($hasChangedShape) {
        $confidence = $confidenceLow
        $Notes.Add('opening instructions differ')
    }
    return [Placed]::new($best.Candidate, $best.Kind, $confidence, ($Notes -join '; '))
}

function Test-LandsOnInstruction {
    [OutputType([bool])]
    param([byte[]] $Image, [uint64] $Start, [uint64] $Displacement)
    [uint64[]] $starts = Get-InstructionStarts $Image $Start ([int]$Displacement + $instructionSlack)
    return $starts -contains ($Start + $Displacement)
}

# A patch site inside a function: place the owning function, then carry the displacement over.
function Resolve-InsideOwner {
    [OutputType([Placed])]
    param(
        [uint64] $OldRva,
        [EdgePlus.Re.Owner] $Owner,
        [EdgePlus.Re.SymbolTable] $Old,
        [EdgePlus.Re.SymbolTable] $New,
        [byte[]] $NewImage,
        [byte[]] $OldImage
    )
    [uint64] $displacement = $OldRva - $Owner.Start
    [string] $ownerLabel = Limit-Text $Old.StartingAt($Owner.Start)[0].Name $ownerLabelLimit
    [Placed] $placed = Resolve-Rva $Owner.Start $Old $New $NewImage $OldImage
    if (-not $placed.IsResolved()) {
        return [Placed]::new($null, $methodFunctionDisplacement, $confidenceNone, "owner ${ownerLabel}: $($placed.Note)")
    }
    [string] $confidence = $placed.Confidence
    [string] $note = $placed.Note
    [uint64] $newSize = $New.Extent($placed.Rva)
    [uint64] $oldSize = $Old.Extent($Owner.Start)
    if ($oldSize -ne $newSize) {
        $confidence = $confidenceLow
        $note += "; owner size $oldSize->$newSize"
    } elseif ($confidence -eq $confidenceHigh) {
        $confidence = $confidenceMedium
    }
    # A patched immediate or displacement byte is legitimate, but only the DLL's own
    # byte check can vouch for it.
    $isPatchedOperand = $NewImage -and -not (Test-LandsOnInstruction $NewImage $placed.Rva $displacement)
    if ($isPatchedOperand) {
        $note += '; inside an instruction (patched operand)'
        $confidence = $confidenceLow
    }
    return [Placed]::new($placed.Rva + $displacement, $methodFunctionDisplacement, $confidence, ('in {0} +0x{1:x} {2}' -f $ownerLabel, $displacement, $note))
}

function Resolve-Rva {
    [OutputType([Placed])]
    param(
        [uint64] $OldRva,
        [EdgePlus.Re.SymbolTable] $Old,
        [EdgePlus.Re.SymbolTable] $New,
        [byte[]] $NewImage,
        [byte[]] $OldImage
    )
    $names = $Old.StartingAt($OldRva)
    [Collections.Generic.List[string]] $notes = @()
    [Vote[]] $votes = @(Get-SymbolVotes $names $OldRva $Old $New $notes)
    if ($votes.Count -gt 0) {
        return Resolve-BySymbol $votes $names $OldRva $New $NewImage $OldImage $notes
    }
    if ($names.Count -eq 0) {
        [EdgePlus.Re.Owner] $owner = $Old.OwnerOf($OldRva)
        if ($owner) {
            return Resolve-InsideOwner $OldRva $owner $Old $New $NewImage $OldImage
        }
    }
    [string] $why = if ($notes.Count) { $notes -join '; ' } else { 'no symbol' }
    return [Placed]::new($null, $methodNone, $confidenceNone, $why)
}
