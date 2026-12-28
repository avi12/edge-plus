<#
.SYNOPSIS
  Writes the key of Google's speech service into the ignored file the native
  split is built with.

.DESCRIPTION
  The speech service answers only requests that carry the Gemini web app's key,
  which every copy of its public page holds. The build reads it from there, so
  the repository keeps no copy and a new build has the current one. Where the
  page is and what the key stands behind are read from
  app\dll\crates\split-core\src\google\api_key_page.rs, which finds it again at
  run time.

  A key that cannot be read never fails the build: the last one stays, or an
  empty one is written, and the DLL reads the page itself when it needs to.

  Run by app\dll\build.cmd. The key is never printed.

.EXAMPLE
  pwsh tools\Export-GoogleKey.ps1
#>
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

[int] $timeoutSeconds = 15
[string] $cratesFolder = Join-Path (Split-Path -Parent $PSScriptRoot) 'app\dll\crates'
[string] $pageSource = Join-Path $cratesFolder 'split-core\src\google\api_key_page.rs'
# Read by the build script of split-native.
[string] $keyFile = Join-Path $cratesFolder 'split-native\generated\api_key.txt'

# The string a constant of api_key_page.rs holds.
function Get-PageConstant {
    [OutputType([string])]
    param([Parameter(Mandatory)] [string] $Name)
    [string] $source = Get-Content -Raw $pageSource
    [System.Text.RegularExpressions.Match] $literal =
        [regex]::Match($source, "\bconst $Name\b[^=;]*=\s*""((?:[^""\\]|\\.)*)""")
    if (-not $literal.Success) {
        throw "api_key_page.rs has no string named $Name."
    }
    return $literal.Groups[1].Value -replace '\\(.)', '$1'
}

function Read-ApiKey {
    [OutputType([string])]
    param()
    [string] $address = 'https://' + (Get-PageConstant 'API_KEY_PAGE_HOST') + (Get-PageConstant 'API_KEY_PAGE_PATH')
    [string] $page = (Invoke-WebRequest $address -TimeoutSec $timeoutSeconds -UserAgent 'Mozilla/5.0').Content
    [string] $marker = [regex]::Escape((Get-PageConstant 'API_KEY_MARKER'))
    [System.Text.RegularExpressions.Match] $found = [regex]::Match($page, "$marker([\w-]+)""")
    if (-not $found.Success) {
        throw "$address no longer carries the key."
    }
    return $found.Groups[1].Value
}

function Write-KeyFile {
    param([Parameter(Mandatory)] [AllowEmptyString()] [string] $ApiKey)
    # An unchanged file keeps its time, so nothing is compiled again for it.
    [bool] $isCurrent = (Test-Path $keyFile) -and [System.IO.File]::ReadAllText($keyFile) -ceq $ApiKey
    if ($isCurrent) {
        return
    }
    New-Item -ItemType Directory -Force (Split-Path -Parent $keyFile) | Out-Null
    [System.IO.File]::WriteAllText($keyFile, $ApiKey)
}

try {
    Write-KeyFile (Read-ApiKey)
    Write-Host "The key of Google's speech service is built in."
} catch {
    [string] $reason = $_.Exception.Message
    if (Test-Path $keyFile) {
        Write-Warning "The key of Google's speech service was not read, so the last one stays: $reason"
    } else {
        Write-KeyFile ''
        Write-Warning "The key of Google's speech service was not read, so the DLL will look for it itself: $reason"
    }
}
