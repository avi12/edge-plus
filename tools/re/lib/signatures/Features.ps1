# Which features use each offsets.h entry: the banner, name and source-file rules,
# and what each feature's own code reaches. Dot-sourced by EdgePlus.Signatures.psm1.

class FeatureRule {
    [string] $Match       # a banner title prefix, or a name pattern
    [string[]] $Features
}

# The banner of offsets.h an entry sits under -> the features that use it. A banner
# not listed here is shared by every feature (the safe default).
[FeatureRule[]] $script:SectionFeatures = @(
    [FeatureRule]@{ Match = 'function RVAs'; Features = @('Split') }
    [FeatureRule]@{ Match = 'pane construction'; Features = @('Split') }
    [FeatureRule]@{ Match = 'tab wiring'; Features = @('Split') }
    [FeatureRule]@{ Match = 'the feed pipeline'; Features = @('Split') }
    [FeatureRule]@{ Match = 'native split data-model grow'; Features = @('Split') }
    [FeatureRule]@{ Match = "the split's 3-dot menu"; Features = @('Split') }
    [FeatureRule]@{ Match = 'collapse'; Features = @('Split') }
    [FeatureRule]@{ Match = 'per-pane hover controls'; Features = @('Split') }
    [FeatureRule]@{ Match = 'the drag grip'; Features = @('Split') }
    [FeatureRule]@{ Match = 'closing one pane'; Features = @('Split') }
    [FeatureRule]@{ Match = 'the dividers between panes'; Features = @('Split') }
    [FeatureRule]@{ Match = '2-pane-only CHECK sites'; Features = @('Split') }
    [FeatureRule]@{ Match = "a split's tabs in the tab list"; Features = @('Split') }
    [FeatureRule]@{ Match = 'theming'; Features = @('Theming') }
    [FeatureRule]@{ Match = "reading mode's page theme"; Features = @('ReadingTheme') }
    [FeatureRule]@{ Match = 'WebUI pages follow the theme'; Features = @('WebUiFollowsTheme', 'RemixTheme') }
    [FeatureRule]@{ Match = "Create a remix's Appearance script"; Features = @('RemixTheme') }
    [FeatureRule]@{ Match = 'web protocol handlers'; Features = @('ProtocolHandlers') }
    [FeatureRule]@{ Match = 'remote debugging prompt'; Features = @('RemoteDebugging') }
    [FeatureRule]@{ Match = "the browser assistant's toolbar button"; Features = @('EnhancedFind') }
    [FeatureRule]@{ Match = 'running a script in a page, and reading a tab'; Features = @('EnhancedFind') }
    [FeatureRule]@{ Match = 'live tab hover preview'; Features = @('LivePreview') }
)
# Names that belong to one feature whatever banner they sit under: the Cyberpunk
# skin's tab outline, tab and omnibox frames and fonts.
[FeatureRule[]] $script:NameFeatures = @(
    [FeatureRule]@{
        Match    = '^(EdgeTabStyleViews_|SkPath_|SkRRect_|Canvas_DrawRoundRect|Tab_IsActive|EdgeTab_IsActive|TabStrip_GetStrokeThickness|LocationBarView_|BubbleBorder_|Font_|FontList_|Label_SetFontList)'
        Features = @('CyberpunkSkin')
    }
)

# The DLL's source files that belong to one feature (paths under app/dll/src,
# a folder ending in /). Usage adds to the banner rules above, never takes away:
# an entry a feature's code reaches (directly, or through edge/api's helpers)
# carries that feature, so the feature stands down when the entry is missing.
# Files not listed (edge/api/, edge/detours/, hooks.h, core/) are shared.
[FeatureRule[]] $script:FileFeatures = @(
    [FeatureRule]@{ Match = 'split/'; Features = @('Split') }
    [FeatureRule]@{ Match = 'layout/'; Features = @('Split') }
    [FeatureRule]@{ Match = 'chrome/pane/'; Features = @('Split') }
    [FeatureRule]@{ Match = 'chrome/tabs/tabdrag.h'; Features = @('Split') }
    [FeatureRule]@{ Match = 'chrome/tabs/drag/'; Features = @('Split') }
    [FeatureRule]@{ Match = 'chrome/tabs/tabrows.h'; Features = @('Split') }
    [FeatureRule]@{ Match = 'chrome/tabs/rows/'; Features = @('Split') }
    [FeatureRule]@{ Match = 'chrome/tabs/tab_views.h'; Features = @('Split') }
    [FeatureRule]@{ Match = 'chrome/tabs/tab_shape.h'; Features = @('CyberpunkSkin') }
    [FeatureRule]@{ Match = 'chrome/tabs/tab_frame.h'; Features = @('CyberpunkSkin') }
    [FeatureRule]@{ Match = 'chrome/tabs/tab_font.h'; Features = @('CyberpunkSkin') }
    [FeatureRule]@{ Match = 'chrome/toolbar/'; Features = @('CyberpunkSkin') }
    [FeatureRule]@{ Match = 'chrome/menu/'; Features = @('CyberpunkSkin') }
    [FeatureRule]@{ Match = 'chrome/tabs/live_preview.h'; Features = @('LivePreview') }
    [FeatureRule]@{ Match = 'theme/skin/cyberpunk_skin.h'; Features = @('CyberpunkSkin') }
    [FeatureRule]@{ Match = 'theme/skin/skin_tone.h'; Features = @('CyberpunkSkin') }
    [FeatureRule]@{ Match = 'theme/theme.h'; Features = @('Theming') }
    [FeatureRule]@{ Match = 'theme/theme_notice.h'; Features = @('Theming') }
    [FeatureRule]@{ Match = 'permissions/protocol_handlers.h'; Features = @('ProtocolHandlers') }
    [FeatureRule]@{ Match = 'permissions/remote_debugging.h'; Features = @('RemoteDebugging') }
    [FeatureRule]@{ Match = 'theme/follow/theme_follow.h'; Features = @('WebUiFollowsTheme', 'RemixTheme') }
    [FeatureRule]@{ Match = 'theme/follow/followed_pages.h'; Features = @('WebUiFollowsTheme', 'RemixTheme') }
    [FeatureRule]@{ Match = 'theme/remix/'; Features = @('RemixTheme') }
    [FeatureRule]@{ Match = 'theme/reading/'; Features = @('ReadingTheme') }
    [FeatureRule]@{ Match = 'find/'; Features = @('EnhancedFind') }
    [FeatureRule]@{ Match = 'assistant/'; Features = @('EnhancedFind') }
)
[string] $script:RvaUsePattern = 'rva::(\w+)'
[string] $script:CallPattern = '\b([A-Z]\w+)\('
# hooks.h's `Install(Feature::kX, edge155::rva::Name, reinterpret_cast<void*>(detour)`.
[string] $script:TaggedInstallPattern = '(?s)Install\(\s*Feature::k(\w+),\s*edge155::rva::(\w+),\s*reinterpret_cast<void\*>\(\s*(?:\w+::)*(\w+)\)'
# A top-level `inline` function of a binding header, up to its closing brace at
# the start of a line.
[string] $script:TopLevelFunctionPattern = '(?ms)^(?:template\s*<[^>]*>\s*)?(?:\[\[nodiscard\]\]\s*)?inline\s+[^;{]*?\b(\w+)\s*\([^;{]*?\)\s*(?:const\s*)?(?:noexcept\s*)?\{.*?^\}'

# {entry base name: feature bits} of what each feature's own code reaches.
function Get-UsageFeatures {
    [OutputType([hashtable])]
    param([string] $SourceRoot, [System.Collections.Specialized.OrderedDictionary] $Bits)
    $root = (Resolve-Path $SourceRoot).Path
    $files = Get-ChildItem $root -Recurse -Include '*.h', '*.cpp' |
        Where-Object { $_.Name -notin 'offsets.h', 'signatures.g.h' }
    # edge/api's helpers: name -> (entries it names, helpers it calls).
    $helperEntries = @{}
    $helperCalls = @{}
    $bindingText = (Get-ChildItem (Join-Path $root 'edge\api') -Recurse -Filter '*.h' | Sort-Object Name |
        ForEach-Object { Read-SourceText $_.FullName }) -join "`n"
    foreach ($function in [regex]::Matches($bindingText, $script:TopLevelFunctionPattern)) {
        $name = $function.Groups[1].Value
        $body = $function.Value
        $helperEntries[$name] = @([regex]::Matches($body, $script:RvaUsePattern) | ForEach-Object { $_.Groups[1].Value })
        $helperCalls[$name] = @([regex]::Matches($body, $script:CallPattern) | ForEach-Object { $_.Groups[1].Value } |
            Where-Object { $_ -ne $name } | Select-Object -Unique)
    }
    $usage = @{}
    # Reach every entry `text` names, directly or through edge/api's helpers.
    $addReach = {
        param([string] $Text, [int] $FeatureBits)
        $reached = [Collections.Generic.HashSet[string]]::new()
        foreach ($use in [regex]::Matches($Text, $script:RvaUsePattern)) {
            [void]$reached.Add($use.Groups[1].Value)
        }
        $pending = [Collections.Generic.Queue[string]]::new()
        $visited = [Collections.Generic.HashSet[string]]::new()
        foreach ($call in [regex]::Matches($Text, $script:CallPattern)) {
            $pending.Enqueue($call.Groups[1].Value)
        }
        while ($pending.Count -gt 0) {
            $helper = $pending.Dequeue()
            $isNewHelper = $helperEntries.ContainsKey($helper) -and $visited.Add($helper)
            if (-not $isNewHelper) {
                continue
            }
            foreach ($entry in $helperEntries[$helper]) {
                [void]$reached.Add($entry)
            }
            foreach ($callee in $helperCalls[$helper]) {
                $pending.Enqueue($callee)
            }
        }
        foreach ($entry in $reached) {
            $usage[$entry] = [int]$usage[$entry] -bor $FeatureBits
        }
    }
    # hooks.h tags each Install with its feature: the hooked entry, and what the
    # detour (when edge/detours/ defines it) reaches, belong to that feature.
    $hooksText = Read-SourceText (Join-Path $root 'edge\hooks.h')
    $detoursText = (Get-ChildItem (Join-Path $root 'edge\detours') -Filter '*.h' | Sort-Object Name |
        ForEach-Object { Read-SourceText $_.FullName }) -join "`n"
    $detours = @{}
    foreach ($function in [regex]::Matches($detoursText, $script:TopLevelFunctionPattern)) {
        $detours[$function.Groups[1].Value] = $function.Value
    }
    foreach ($install in [regex]::Matches($hooksText, $script:TaggedInstallPattern)) {
        $featureBits = [int]$Bits[$install.Groups[1].Value]
        $usage[$install.Groups[2].Value] = [int]$usage[$install.Groups[2].Value] -bor $featureBits
        $detour = $install.Groups[3].Value
        if ($detours.ContainsKey($detour)) {
            & $addReach $detours[$detour] $featureBits
        }
    }
    foreach ($file in $files) {
        $relative = $file.FullName.Substring($root.Length + 1).Replace('\', '/')
        [string[]] $features = $null
        foreach ($rule in $script:FileFeatures) {
            if ($relative.StartsWith($rule.Match, [StringComparison]::Ordinal)) {
                $features = $rule.Features
                break
            }
        }
        if (-not $features) {
            continue
        }
        [int] $featureBits = 0
        foreach ($feature in $features) {
            $featureBits = $featureBits -bor $Bits[$feature]
        }
        & $addReach (Read-SourceText $file.FullName) $featureBits
    }
    return $usage
}

# {name: bit} of the DLL's Feature enum, read from the header that owns the numbers.
function Get-FeatureBits {
    [OutputType([System.Collections.Specialized.OrderedDictionary])]
    param([string] $Header)
    $bits = [ordered]@{}
    foreach ($match in [regex]::Matches((Read-SourceText $Header), $script:FeatureBitPattern)) {
        $bits[$match.Groups[1].Value] = [int]$match.Groups[2].Value
    }
    if ($bits.Count -eq 0) {
        throw "no kFeatureBit constants in $Header"
    }
    return $bits
}
function Get-EntryFeatures {
    [OutputType([int])]
    param([string] $Name, [string] $Section, [System.Collections.Specialized.OrderedDictionary] $Bits)
    $base = $Name -replace $script:ArrayIndexSuffix, ''
    [string[]] $features = $null
    foreach ($rule in $script:NameFeatures) {
        if ($base -cmatch $rule.Match) {
            $features = $rule.Features
            break
        }
    }
    if (-not $features) {
        foreach ($rule in $script:SectionFeatures) {
            $isUnderBanner = $Section -and $Section.StartsWith($rule.Match, [StringComparison]::Ordinal)
            if ($isUnderBanner) {
                $features = $rule.Features
                break
            }
        }
    }
    if (-not $features) {
        $features = [string[]]$Bits.Keys
    }
    [int] $sum = 0
    foreach ($feature in $features) {
        $sum += $Bits[$feature]
    }
    return $sum
}
