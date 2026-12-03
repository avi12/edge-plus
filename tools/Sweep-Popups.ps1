<#
.SYNOPSIS
  Opens a catalogue of Edge popups one after another and checks each one's top
  border line against the Cyberpunk skin's rule.

.DESCRIPTION
  The rule (docs/re/cyberpunk-skin.md, "Menu border"): every popup's border
  carries a 1px red line on its top edge (like a CSS border), except a bubble
  that hangs from an anchor directly above it (a bubble with a top arrow:
  favorites, profile, site-info, downloads). Every menu has the line.

  Runs in a throwaway Edge (its own --user-data-dir and LOCALAPPDATA under
  app\dll\out\, found and killed by that marker only) with a private-unload-name
  copy of the DLL injected into that one pid, the skin forced on (channel code
  908) and dark (905). Input goes only to window handles enumerated from that
  pid and asserted before every post, never to a screen point; every popup is
  captured with PrintWindow. After each step every other window of the pid is
  listed: one the catalogue does not name is reported UNKNOWN with its top-row
  colour.

  It injects only into the Edge it starts, but `bun run dev` injects into every
  Edge, so run it on a desktop of its own when that is running.

.EXAMPLE
  pwsh tools\Sweep-Popups.ps1
#>
[CmdletBinding()]
param(
  [string]$DllPath = '',
  [string]$InjectPath = '',
  [string]$EdgePath = 'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe',
  [string]$OutRoot = '',
  [string[]]$Only = @()
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$repositoryRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$buildDirectory = Join-Path $repositoryRoot 'app\dll\build'
if (-not $DllPath) {
  $DllPath = Join-Path $buildDirectory 'edgeplus-split.dll'
}
if (-not $InjectPath) {
  $InjectPath = Join-Path $buildDirectory 'inject.exe'
}
if (-not $OutRoot) {
  $OutRoot = Join-Path $repositoryRoot 'app\dll\out'
}

. (Join-Path $PSScriptRoot 'sweep/Types.ps1')
. (Join-Path $PSScriptRoot 'sweep/Catalogue.ps1')
. (Join-Path $PSScriptRoot 'sweep/Window.ps1')
. (Join-Path $PSScriptRoot 'sweep/Session.ps1')

$shots = Join-Path $OutRoot 'shots-re'
New-Item -ItemType Directory -Force $shots | Out-Null
$session = Start-EdgeSession $OutRoot $DllPath $InjectPath $EdgePath
$rows = [System.Collections.Generic.List[Row]]::new()
try {
  # Windows that were open before any step (Edge's first-run window) are
  # reported once, as the rule would judge them.
  $baselinePopups = @($session.Baseline | Where-Object { $_ -ne $session.Main })
  foreach ($each in $baselinePopups) {
    $row = [Row]::new()
    $row.Popup = 'first-run window (open from the start)'
    $size = [SweepWin]::Size($each)
    $row.Size = "$($size[0])x$($size[1])"
    $row.TopRow = '#' + [SweepWin]::TopRowMiddle($each, (Join-Path $shots 'sweep-baseline.png'))
    $row.Expected = [TopLine]::Line
    $row.Verdict = [string](Get-Verdict $row.TopRow.Substring(1) ([TopLine]::Line))
    $rows.Add($row)
  }

  foreach ($popup in $catalogue) {
    # -Only names a popup with underscores for its spaces: overflow_menu.
    $isSelected = $Only.Count -eq 0 -or $Only -contains ($popup.Name -replace ' ', '_')
    if (-not $isSelected) {
      continue
    }
    Invoke-Steps $session $popup.Steps
    Start-Sleep -Milliseconds $script:SubmenuSettleMilliseconds
    $open = @(Get-Popups $session.ProcessId $session.Main $session.Baseline)
    $slug = $popup.Name -replace '[^A-Za-z0-9]+', '-'
    for ($index = 0; $index -lt $open.Count; $index++) {
      $row = [Row]::new()
      $isNamed = $index -lt $popup.WindowNames.Count
      $row.Popup = if ($isNamed) { "$($popup.Name): $($popup.WindowNames[$index])" } else { "$($popup.Name): UNNAMED WINDOW" }
      $size = [SweepWin]::Size($open[$index])
      $row.Size = "$($size[0])x$($size[1])"
      $topRow = [SweepWin]::TopRowMiddle($open[$index], (Join-Path $shots "sweep-$slug-$index.png"))
      $row.TopRow = "#$topRow"
      if ($isNamed) {
        $row.Expected = [string]$popup.Expected[$index]
        $row.Verdict = [string](Get-Verdict $topRow $popup.Expected[$index])
      } else {
        $row.Expected = '?'
        $row.Verdict = [string][Verdict]::Unknown
      }
      $rows.Add($row)
    }
    if ($open.Count -lt $popup.WindowNames.Count) {
      $row = [Row]::new()
      $row.Popup = "$($popup.Name): only $($open.Count) of $($popup.WindowNames.Count) windows opened"
      $row.Size = '-'
      $row.TopRow = '-'
      $row.Expected = '-'
      $row.Verdict = [string][Verdict]::Fail
      $rows.Add($row)
    }
    $isClosed = Close-Popups $session
    if (-not $isClosed) {
      # A popup that would not close: start over in a fresh Edge.
      Stop-EdgeSession $session
      $session = Start-EdgeSession $OutRoot $DllPath $InjectPath $EdgePath
    }
  }
} finally {
  Stop-EdgeSession $session
}

$rows | Format-Table -AutoSize | Out-String | Write-Host
$remaining = @(Get-Remaining $session.Marker)
Write-Host "Edge processes left from this run: $($remaining.Count)"
$hasProblem = @($rows | Where-Object { $_.Verdict -ne [string][Verdict]::Pass }).Count -gt 0
if ($hasProblem) {
  exit 1
}
