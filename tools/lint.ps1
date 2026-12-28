<#
.SYNOPSIS
The repo's lint gate over the DLL's C++ and Rust and the panel's Rust and TypeScript; non-zero exit on any finding.
.DESCRIPTION
Passes: clang-format, clang-tidy, C++ restricted syntax, rustfmt and clippy
over the DLL's Rust (app\dll\crates), shared.g.rs
freshness, signatures.g.h listing exactly offsets.h's entries, the panel's own gate (oxlint, oxfmt, stylelint, clippy, rustfmt, tsc,
fallow, winui-svelte's check:editor), and ui/protocol.g.ts freshness.
.PARAMETER Fix
Apply clang-format -i, clang-tidy --fix, cargo fmt, clippy --fix and the panel's fixers, then re-check.
.PARAMETER Staged
Only files staged for commit (what the pre-commit hook runs).
.PARAMETER InstallHook
Point git at .githooks so commits are gated.
#>
[CmdletBinding()]
param(
    [switch]$Fix,
    [switch]$Staged,
    [switch]$InstallHook
)

# A legal construct that is not how this codebase is written.
class RestrictedSyntaxRule {
    [string] $Pattern
    [string] $Message

    RestrictedSyntaxRule([string] $pattern, [string] $message) {
        $this.Pattern = $pattern
        $this.Message = $message
    }
}

$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'EdgePlus.Build.psm1') -Force
[string] $root = Get-RepoRoot

if ($InstallHook) {
    git -C $root config core.hooksPath .githooks
    Write-Host "[lint] pre-commit hook enabled (git config core.hooksPath .githooks)"
    exit 0
}

# external\ (MinHook) is vendored and stays close to upstream, so it is not linted.
[string] $nativeRoot = 'app/dll'
function Select-Sources {
    [OutputType([string[]])]
    param([string[]] $Paths)
    return @($Paths | Where-Object { $_ -match "^$nativeRoot/(src|test)/.*\.(cpp|h)$" })
}

[string[]] $files = if ($Staged) {
    Select-Sources (git -C $root diff --cached --name-only --diff-filter=ACMR)
} else {
    # Files on disk, new ones too: git's index still names a moved file's old path.
    Select-Sources (git -C $root ls-files -co --exclude-standard '*.cpp' '*.h' | Sort-Object -Unique |
        Where-Object { Test-Path (Join-Path $root $_) })
}
[string[]] $full = @($files | ForEach-Object { Join-Path $root $_ })
[bool] $hasCppInScope = $full.Count -gt 0

[bool] $formatOk = $true
[bool] $tidyOk = $true
[bool] $syntaxOk = $true
if (-not $hasCppInScope) {
    Write-Host "[lint] no C++ in scope"
}

if ($hasCppInScope) {
    Write-Host "[lint] clang-format ($($full.Count) files)"
    if ($Fix) {
        & clang-format -i --style=file $full
    }
    & clang-format --dry-run --Werror --style=file $full 2>&1 | ForEach-Object { Write-Host $_ }
    $formatOk = $LASTEXITCODE -eq 0

    # Headers are analysed through the units that include them (HeaderFilterRegex
    # decides what is reported), so a staged header alone still needs every unit.
    # clang-cl reads the MSVC build's own flags from edgeplus-split.buildscript.
    [string[]] $units = @(Select-Sources (git -C $root ls-files -co --exclude-standard '*.cpp' | Sort-Object -Unique | Where-Object { Test-Path (Join-Path $root $_) }) |
        ForEach-Object { Join-Path $root $_ })
    [string] $vcvars = Get-VcVarsPath

    [string] $nativeDir = Join-Path $root ($nativeRoot -replace '/', '\')
    [string] $standard = Get-BuildSetting 'project:edgeplus-split' 'std'
    [string[]] $defines = (Get-BuildSetting 'project:edgeplus-split' 'defines') -split ',' |
        ForEach-Object { '/D' + $_.Trim() }
    [string[]] $includes = (Get-BuildSetting 'project:edgeplus-split' 'includes') -split ',' |
        ForEach-Object { '/I"' + (Join-Path $nativeDir ($_.Trim() -replace '/', '\')) + '"' }
    [string] $clangArgs = "--driver-mode=cl /EHsc /std:c++$standard " + (($defines + $includes) -join ' ')
    # The unit tests' shared harness (test\check.h).
    $clangArgs += ' /I"' + (Join-Path $nativeDir 'test') + '"'
    [string] $tidyFlags = if ($Fix) { '--fix --fix-errors' } else { '' }

    Write-Host "[lint] clang-tidy ($($units.Count) translation units)"
    # Fixes go into headers that the units share, so -Fix takes one at a time.
    [int] $unitsAtOnce = if ($Fix) { 1 } else { [Environment]::ProcessorCount }
    [string[]] $findings = @($units | ForEach-Object -ThrottleLimit $unitsAtOnce -Parallel {
            [string] $cmd = "call `"$using:vcvars`" >nul 2>&1 && clang-tidy --quiet $using:tidyFlags `"$_`" -- $using:clangArgs"
            [string[]] $out = @(cmd /c $cmd 2>&1)
            if ($LASTEXITCODE -ne 0) {
                "$_ (exit $LASTEXITCODE)"
                $out
            }
        })
    $tidyOk = $findings.Count -eq 0
    # A header's finding comes once from every unit that includes it.
    $findings | Select-Object -Unique | ForEach-Object { Write-Host $_ }

    # No fixer on purpose: each is the author's judgement.
    [RestrictedSyntaxRule[]] $restrictedSyntax = @(
        [RestrictedSyntaxRule]::new(
            'for\s*\(\s*;\s*;\s*\)',
            'Use `while (true)` for an infinite loop. `for (;;)` reads as a for loop someone forgot to finish writing.')
        # A g_ global or an o_ hook original, declared without constinit.
        [RestrictedSyntaxRule]::new(
            '^inline\s+(?!constexpr\b|constinit\b)[\w:<>, ]+[*&]?\s+[go]_\w+\s*(\[[^\]]*\])?\s*(=|\{|;)',
            'Declare a mutable global `inline constinit`: a dynamic initializer would run in DllMain under the loader lock, in an order the linker picks.')
    )

    Write-Host "[lint] restricted syntax ($($restrictedSyntax.Count) rules)"
    foreach ($path in $full) {
        [int] $lineNumber = 0
        foreach ($line in [System.IO.File]::ReadAllLines($path)) {
            $lineNumber++
            # A rule names a construct, not a mention of one, so comments go first.
            [string] $code = $line -replace '//.*$', ''
            foreach ($rule in $restrictedSyntax) {
                [bool] $isRestricted = $code -match $rule.Pattern
                if ($isRestricted) {
                    $syntaxOk = $false
                    Write-Host "${path}:${lineNumber}: $($rule.Message)"
                }
            }
        }
    }
}

# The DLL's Rust, from its own folder: .cargo\config.toml lies there. Like the
# panel's, it is checked as a project, not a file list.
[bool] $cratesOk = $true
if (-not $Staged) {
    Write-Host "[lint] the DLL's Rust (rustfmt, clippy)"
    Push-Location (Join-Path $root "$nativeRoot/crates")
    try {
        if ($Fix) {
            & cargo clippy --quiet --workspace --all-targets --locked --fix --allow-dirty --allow-staged
            & cargo fmt --all
        }
        & cargo fmt --all --check
        [bool] $isRustFormatted = $LASTEXITCODE -eq 0
        & cargo clippy --quiet --workspace --all-targets --locked -- -D warnings
        $cratesOk = $isRustFormatted -and $LASTEXITCODE -eq 0
    } finally {
        Pop-Location
    }
}

# A checked-in shared.g.rs that disagrees with the @share markers means a C++
# value moved and the commit carries a stale generated file.
[bool] $sharedOk = $true
if (-not $Staged) {
    & pwsh -NoProfile -File (Join-Path $PSScriptRoot 'Export-SharedConstants.ps1') -Check
    $sharedOk = $LASTEXITCODE -eq 0
}

# A signature table that lists other entries than offsets.h leaves an address
# the DLL cannot place on another Edge build, and the feature that uses it
# would look available (tools/re: edge-re new-signature-table).
[bool] $signaturesOk = $true
if (-not $Staged) {
    & cargo run --quiet --release --manifest-path (Join-Path $PSScriptRoot 're\Cargo.toml') -- new-signature-table --check
    $signaturesOk = $LASTEXITCODE -eq 0
}

# The panel: oxlint, oxfmt, stylelint, clippy at -D warnings, rustfmt, tsc and the
# fallow audit (its package.json), and the window's protocol, which `cargo
# test` writes from protocol.rs, still matching what is committed. Skipped
# under -Staged: these run on the project, not a file list.
[bool] $panelOk = $true
if (-not $Staged) {
    [string] $panel = Join-Path $root 'app\panel'
    [string] $script = if ($Fix) { 'lint' } else { 'lint:verify' }

    Write-Host "[lint] panel (bun run $script)"
    & bun run --cwd $panel $script
    $panelOk = $LASTEXITCODE -eq 0

    [string] $protocol = Join-Path $panel 'ui\protocol.g.ts'
    [string] $before = (Get-FileHash $protocol).Hash
    Write-Host '[lint] window protocol (cargo test export_the_window_types)'
    & cargo test --manifest-path (Join-Path $panel 'src-tauri\Cargo.toml') --quiet export_the_window_types | Out-Null
    [bool] $isProtocolCurrent = $LASTEXITCODE -eq 0 -and (Get-FileHash $protocol).Hash -eq $before
    if (-not $isProtocolCurrent) {
        Write-Host '[lint] ui/protocol.g.ts was out of date with protocol.rs; it is rewritten now, commit it.'
        $panelOk = $false
    }
}

[bool] $isClean = $formatOk -and $tidyOk -and $syntaxOk -and $cratesOk -and $sharedOk -and $signaturesOk -and $panelOk
if ($isClean) {
    Write-Host "[lint] clean"
    exit 0
}
Write-Host "[lint] FAILED (format=$formatOk tidy=$tidyOk syntax=$syntaxOk crates=$cratesOk shared=$sharedOk signatures=$signaturesOk panel=$panelOk)"
exit 1
