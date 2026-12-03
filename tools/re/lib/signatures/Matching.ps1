# How an entry's probes are chosen: signatures grown until unique, and the code
# that stands for an entry which has none. Dot-sourced by EdgePlus.Signatures.psm1.

# The shortest signature that finds the code at Rva, never running past the end of
# its function (the bytes after it are the next function's); $null when no
# signature picks it out.
function Find-Signature {
    [OutputType([EdgePlus.Re.Located])]
    param(
        [EdgePlus.Re.PeImage] $Image,
        [EdgePlus.Re.SignatureScanner] $Scanner,
        [uint32] $Rva,
        [EdgePlus.Re.SignatureLevel] $Level = [EdgePlus.Re.SignatureLevel]::RelocationAware,
        [int] $MaximumLength = $script:DefaultMaximumLength
    )
    $end = $Image.FunctionEnd($Rva)
    [int] $extent = if ($null -ne $end) { $end - $Rva } else { $MaximumLength }
    [int] $length = [Math]::Min($MaximumLength, $extent)
    $code = $Image.Read($Rva, $length + [EdgePlus.Re.SignatureDecoder]::InstructionSlack)
    $full = [EdgePlus.Re.SignatureDecoder]::MaskedBytes($code, $Level, $length)
    if ($null -eq $full) {
        return $null
    }
    $found = $Scanner.ShortestUnique($full, $Rva)
    if ($null -eq $found) {
        return $null
    }
    $total = $found.Ties.Count + 1
    if ($total -gt $script:MaximumTies) {
        return $null
    }
    [uint32[]] $places = @($found.Ties) + $Rva | Sort-Object
    return [EdgePlus.Re.Located]@{
        Signature    = $found.Signature
        Ordinal      = [Array]::IndexOf($places, $Rva)
        Total        = $total
        FunctionSize = $extent
    }
}

# An independent signature of the same function, taken from its second half, for a
# second opinion on a hit of the first; $null when the function is too short to have
# one.
function Find-SecondWindow {
    [OutputType([EdgePlus.Re.PlacedProbe])]
    param(
        [EdgePlus.Re.PeImage] $Image,
        [EdgePlus.Re.SignatureScanner] $Scanner,
        [uint32] $Rva,
        [EdgePlus.Re.SignatureLevel] $Level,
        [int] $FirstLength
    )
    $end = $Image.FunctionEnd($Rva)
    if ($null -eq $end) {
        return $null
    }
    [int] $size = $end - $Rva
    [int] $wanted = [Math]::Max($FirstLength, [Math]::Min([Math]::Floor($size / 2), $script:SecondWindowFarLimit))
    $code = $Image.Read($Rva, [Math]::Min($size, $wanted + $script:SecondWindowSlack))
    $position = [EdgePlus.Re.SignatureDecoder]::InstructionAtOrAfter($code, $wanted)
    if ($position -lt 0) {
        return $null
    }
    if ($size - $position -lt $script:SecondWindowMinimumTail) {
        return $null
    }
    $located = Find-Signature $Image $Scanner ($Rva + $position) $Level $script:SecondWindowLength
    $isUsable = $null -ne $located -and $located.IsUnique
    if (-not $isUsable) {
        return $null
    }
    return [EdgePlus.Re.PlacedProbe]@{ Offset = $position; Located = $located }
}

# Up to four probes of the code at Rva: strict then tolerant, the opening then a
# window further in.
function Get-Probes {
    [OutputType([EdgePlus.Re.PlacedProbe])]
    param(
        [EdgePlus.Re.PeImage] $Image,
        [EdgePlus.Re.SignatureScanner] $Scanner,
        [uint32] $Rva,
        [int] $MaximumLength
    )
    $probes = [Collections.Generic.List[EdgePlus.Re.PlacedProbe]]::new()
    $seen = [Collections.Generic.HashSet[string]]::new()
    foreach ($level in [EdgePlus.Re.SignatureLevel]::RelocationAware, [EdgePlus.Re.SignatureLevel]::Tolerant) {
        $first = Find-Signature $Image $Scanner $Rva $level $MaximumLength
        if ($null -eq $first) {
            continue
        }
        $candidates = [Collections.Generic.List[EdgePlus.Re.PlacedProbe]]::new()
        $candidates.Add([EdgePlus.Re.PlacedProbe]@{ Offset = 0; Located = $first })
        $second = Find-SecondWindow $Image $Scanner $Rva $level $first.Signature.Length
        if ($null -ne $second) {
            $candidates.Add($second)
        }
        foreach ($candidate in $candidates) {
            $located = $candidate.Located
            $key = '{0}|{1}|{2}|{3}' -f $candidate.Offset, $located.Signature.Text(), $located.Ordinal, $located.Total
            if ($seen.Add($key)) {
                $probes.Add($candidate)
            }
        }
    }
    return , [EdgePlus.Re.PlacedProbe[]]@($probes | Select-Object -First $script:ProbesPerEntry)
}

# How the code at Rva opens, masked: what a call into it must still land on.
function Get-TargetPattern {
    [OutputType([string])]
    param([EdgePlus.Re.PeImage] $Image, [uint32] $Rva)
    $code = $Image.Read($Rva, $script:TargetPatternLength + [EdgePlus.Re.SignatureDecoder]::InstructionSlack)
    $length = [EdgePlus.Re.SignatureDecoder]::OpeningLength($code, $script:TargetPatternLength)
    if ($length -eq 0) {
        return ''
    }
    $found = [EdgePlus.Re.SignatureDecoder]::MaskedBytes($code, [EdgePlus.Re.SignatureLevel]::RelocationAware, $length)
    if ($null -eq $found) {
        return ''
    }
    return $found.Text()
}

class Host {
    [uint32] $Start
    [int] $OperandOffset
    [int] $OperandExtra
    [object[]] $Probes      # EdgePlus.Re.PlacedProbe
    [uint32] $Size
}

# The code an entry stands on, fingerprinted whole: on another line of Edge a
# feature runs only while every entry's body is the code it was reversed from
# (signature_table.h's Body).
class Body {
    [uint64] $Hash
    [int[]] $MaskOffsets
    [uint32] $Size
    [uint32] $Offset        # from the body's start to the entry's own anchor
    [bool] $IsListed        # the body is a function of the exception table
}

# The fingerprint of the Size bytes at Start; $null when there are none.
function Get-Body {
    [OutputType([Body])]
    param(
        [EdgePlus.Re.PeImage] $Image,
        [uint32] $Start,
        [uint32] $Size,
        [uint32] $Offset,
        [bool] $IsListed
    )
    if ($Size -eq 0) {
        return $null
    }
    $code = $Image.Read($Start, [int]$Size)
    $mask = [EdgePlus.Re.SignatureDecoder]::BodyMaskOffsets($code)
    return [Body]@{
        Hash        = [EdgePlus.Re.SignatureDecoder]::BodyHash($code, $mask)
        MaskOffsets = [int[]]$mask.ToArray()
        Size        = $Size
        Offset      = $Offset
        IsListed    = $IsListed
    }
}

# The body of the exception-table function holding Rva, $Offset from its start.
function Get-ContainingBody {
    [OutputType([Body])]
    param([EdgePlus.Re.PeImage] $Image, [uint32] $Rva)
    $start = $Image.FunctionStart($Rva)
    if ($null -eq $start) {
        return $null
    }
    return Get-Body $Image $start ($Image.FunctionEnd($Rva) - $start) ($Rva - $start) $true
}

# A function that refers to the data at Rva and has a signature, or $null.
function Find-DataHost {
    [OutputType([Host])]
    param(
        [EdgePlus.Re.PeImage] $Image,
        [EdgePlus.Re.SignatureScanner] $Scanner,
        [System.Collections.Generic.Dictionary[uint32, System.Collections.Generic.List[EdgePlus.Re.RipReference]]] $References,
        [uint32] $Rva
    )
    $list = $null
    if (-not $References.TryGetValue($Rva, [ref]$list)) {
        return $null
    }
    $sorted = [Collections.Generic.List[EdgePlus.Re.RipReference]]::new($list)
    $sorted.Sort()
    foreach ($reference in $sorted) {
        $functionStart = $Image.FunctionStart($reference.DisplacementRva)
        if ($null -eq $functionStart) {
            continue
        }
        $probes = Get-Probes $Image $Scanner $functionStart $script:DefaultMaximumLength
        if ($probes.Count -gt 0) {
            return [Host]@{
                Start         = $functionStart
                OperandOffset = $reference.DisplacementRva - $functionStart
                OperandExtra  = $reference.Extra
                Probes        = $probes
                Size          = $Image.FunctionEnd($reference.DisplacementRva) - $functionStart
            }
        }
    }
    return $null
}

# A function that calls Target and has a signature, or $null: the caller found by
# signature, the call in it and the call's target stand in for a signature of the
# target itself.
function Find-CalleeHost {
    [OutputType([Host])]
    param(
        [EdgePlus.Re.PeImage] $Image,
        [EdgePlus.Re.SignatureScanner] $Scanner,
        [System.Collections.Generic.Dictionary[uint32, System.Collections.Generic.List[uint32]]] $Callers,
        [uint32] $Target
    )
    $list = $null
    if (-not $Callers.TryGetValue($Target, [ref]$list)) {
        return $null
    }
    $sorted = [Collections.Generic.List[uint32]]::new($list)
    $sorted.Sort()
    foreach ($displacementRva in $sorted) {
        $hostStart = $Image.FunctionStart($displacementRva)
        $isOtherFunction = $null -ne $hostStart -and $hostStart -ne $Target
        if (-not $isOtherFunction) {
            continue
        }
        $probes = Get-Probes $Image $Scanner $hostStart $script:DefaultMaximumLength
        if ($probes.Count -gt 0) {
            return [Host]@{
                Start         = $hostStart
                OperandOffset = $displacementRva - $hostStart
                OperandExtra  = 0
                Probes        = $probes
                Size          = $Image.FunctionEnd($hostStart) - $hostStart
            }
        }
    }
    return $null
}
