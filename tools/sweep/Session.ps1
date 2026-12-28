# The throwaway Edge: started, driven and stopped, and each popup judged.
# Dot-sourced by Sweep-Popups.ps1.

class EdgeSession {
  [string]$Marker
  [string]$Directory
  [string]$Dll
  [System.Diagnostics.Process]$Process
  [uint32]$ProcessId
  [IntPtr]$Main
  [IntPtr[]]$Baseline
}

function Start-EdgeSession([string]$outRoot, [string]$dllPath, [string]$injectPath, [string]$edgePath) {
  $ticks = [DateTime]::UtcNow.Ticks
  $session = [EdgeSession]::new()
  $session.Marker = "re-sweep-$ticks"
  $session.Directory = Join-Path $outRoot $session.Marker
  New-Item -ItemType Directory -Force (Join-Path $session.Directory 'profile'), (Join-Path $session.Directory 'localappdata\EdgePlus') | Out-Null

  # A copy whose unload event is private: the session-wide one is signalled by
  # other Edge+ instances.
  $bytes = [IO.File]::ReadAllBytes($dllPath)
  $from = [Text.Encoding]::Unicode.GetBytes('edgeplus-split-unload')
  $privateName = ("edgeplus-sw$($ticks % 10000)-unload").PadRight(21, 'x').Substring(0, 21)
  $to = [Text.Encoding]::Unicode.GetBytes($privateName)
  for ($i = 0; $i -lt $bytes.Length - $from.Length; $i++) {
    $isMatch = $true
    for ($j = 0; $j -lt $from.Length; $j++) {
      if ($bytes[$i + $j] -ne $from[$j]) {
        $isMatch = $false
        break
      }
    }
    if ($isMatch) {
      [Array]::Copy($to, 0, $bytes, $i, $to.Length)
    }
  }
  $dll = Join-Path $outRoot "edgeplus-split-sweep-$ticks.dll"
  [IO.File]::WriteAllBytes($dll, $bytes)
  $session.Dll = $dll

  $info = New-Object Diagnostics.ProcessStartInfo $edgePath
  $profile = Join-Path $session.Directory 'profile'
  $info.Arguments = "--user-data-dir=`"$profile`" --no-first-run --no-default-browser-check --disable-component-update --window-position=100,100 --window-size=1200,800 about:blank"
  $info.UseShellExecute = $false
  $info.EnvironmentVariables['LOCALAPPDATA'] = Join-Path $session.Directory 'localappdata'
  $session.Process = [Diagnostics.Process]::Start($info)
  $session.ProcessId = [uint32]$session.Process.Id

  $session.Main = [IntPtr]::Zero
  for ($tries = 0; $tries -lt 60 -and $session.Main -eq [IntPtr]::Zero; $tries++) {
    Start-Sleep -Milliseconds 500
    foreach ($each in [ProcessWindow]::Of($session.ProcessId)) {
      if ([ProcessWindow]::ClassName($each) -eq $script:MainClass -and [ProcessWindow]::Rect($each).Width -eq 1200) {
        $session.Main = $each
      }
    }
  }
  if ($session.Main -eq [IntPtr]::Zero) {
    throw 'the test Edge opened no main window'
  }
  Start-Sleep -Seconds $script:EdgeStartSeconds
  & $injectPath $session.ProcessId $dll | Out-Null
  $log = Join-Path $session.Directory 'localappdata\EdgePlus\split-native.log'
  for ($tries = 0; $tries -lt 60; $tries++) {
    Start-Sleep -Seconds 1
    $isInjected = (Get-Content $log -Raw -ErrorAction SilentlyContinue) -match 'subclassed'
    if ($isInjected) {
      break
    }
  }
  Start-Sleep -Seconds 2
  Send-Control $session ([ControlCode]::SkinOn) 0
  Start-Sleep -Milliseconds 800
  Send-Control $session ([ControlCode]::Theme) 2
  Start-Sleep -Seconds 2
  $session.Baseline = @([ProcessWindow]::Of($session.ProcessId) | Where-Object { [ProcessWindow]::ClassName($_) -eq $script:MainClass })
  return $session
}

function Send-Control([EdgeSession]$session, [ControlCode]$code, [int]$argument) {
  Assert-Mine $session.Main $session.ProcessId
  $message = [SweepInput]::RegisterWindowMessageW('edgeplus.addpane')
  [void][SweepInput]::PostMessageW($session.Main, $message, [IntPtr][int]$code, [IntPtr]$argument)
}

# Kills only the processes whose command line carries this session's marker, then
# deletes the profile and DLL copy: each run leaves hundreds of megabytes otherwise.
function Stop-EdgeSession([EdgeSession]$session) {
  Get-CimInstance Win32_Process -Filter "Name='msedge.exe'" |
    Where-Object { $_.CommandLine -like "*$($session.Marker)*" } |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
  if (-not $session.Process.HasExited) {
    Stop-Process -Id $session.Process.Id -Force -ErrorAction SilentlyContinue
  }
  # Edge releases its files a moment after the processes end.
  for ($tries = 0; $tries -lt 10 -and (Test-Path $session.Directory); $tries++) {
    Start-Sleep -Milliseconds 500
    Remove-Item -LiteralPath $session.Directory, $session.Dll -Recurse -Force -ErrorAction SilentlyContinue
  }
}

function Get-Remaining([string]$marker) {
  @(Get-CimInstance Win32_Process -Filter "Name='msedge.exe'" | Where-Object { $_.CommandLine -like "*$marker*" })
}

function Invoke-Steps([EdgeSession]$session, [Step[]]$steps) {
  foreach ($step in $steps) {
    switch ($step.Kind) {
      ([StepKind]::ClickMain) { Send-Mouse $session.Main $session.ProcessId $step.X $step.Y $false }
      ([StepKind]::RightClickMain) { Send-Mouse $session.Main $session.ProcessId $step.X $step.Y $true }
      ([StepKind]::Wait) { Start-Sleep -Milliseconds ([int]($step.Seconds * 1000)) }
      ([StepKind]::ClickPopup) {
        $popups = @(Get-Popups $session.ProcessId $session.Main $session.Baseline)
        if ($popups.Count -le $step.Rank) {
          throw "no popup of rank $($step.Rank) to click in"
        }
        Send-Mouse $popups[$step.Rank] $session.ProcessId $step.X $step.Y $false
      }
    }
  }
}

function Close-Popups([EdgeSession]$session) {
  for ($tries = 0; $tries -lt 4; $tries++) {
    $open = @(Get-Popups $session.ProcessId $session.Main $session.Baseline)
    if ($open.Count -eq 0) {
      return $true
    }
    foreach ($each in $open) {
      Send-Escape $each $session.ProcessId
    }
    Start-Sleep -Milliseconds 700
  }
  return @(Get-Popups $session.ProcessId $session.Main $session.Baseline).Count -eq 0
}

function Get-Verdict([string]$topRow, [TopLine]$expected) {
  $red = [Convert]::ToInt32($topRow.Substring(0, 2), 16)
  $green = [Convert]::ToInt32($topRow.Substring(2, 2), 16)
  $hasLine = $red -ge $script:LineRedMinimum -and $green -le $script:LineGreenMaximum
  $isAsExpected = $hasLine -eq ($expected -eq [TopLine]::Line)
  if ($isAsExpected) {
    return [Verdict]::Pass
  }
  return [Verdict]::Fail
}
