# Input posted only to windows of the test Edge, and what the sweep reads of its
# popups. Dot-sourced by Sweep-Popups.ps1.

. (Join-Path $PSScriptRoot '../../app/panel/scripts/desktop/window-tools.ps1')

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class SweepInput {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)]
  public static extern uint RegisterWindowMessageW(string name);
  [DllImport("user32.dll")]
  public static extern bool PostMessageW(IntPtr hwnd, uint message, IntPtr wparam, IntPtr lparam);
}
'@

function Get-Popups([uint32]$edgePid, [IntPtr]$main, [IntPtr[]]$known) {
  [ProcessWindow]::Of($edgePid) | Where-Object {
    $isPopup = $_ -ne $main -and [ProcessWindow]::ClassName($_) -eq $script:MainClass -and $known -notcontains $_
    $isPopup
  } | Sort-Object { $size = [ProcessWindow]::Rect($_); -($size.Width * $size.Height) }
}

# Saves a PNG of the popup and returns the hex colour in the middle of its top row.
function Get-TopRowMiddle([IntPtr]$hwnd, [string]$path) {
  [System.Drawing.Bitmap]$bitmap = Get-WindowBitmap $hwnd
  try {
    $bitmap.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    [int]$middle = [Math]::Floor($bitmap.Width / 2)
    [System.Drawing.Color]$color = $bitmap.GetPixel($middle, 0)
    return '{0:x2}{1:x2}{2:x2}' -f $color.R, $color.G, $color.B
  } finally {
    $bitmap.Dispose()
  }
}

function Assert-Mine([IntPtr]$hwnd, [uint32]$edgePid) {
  $owner = [ProcessWindow]::OwnerOf($hwnd)
  if ($owner -ne $edgePid) {
    throw "hwnd $hwnd belongs to pid $owner, not the test Edge $edgePid"
  }
}

function Send-Mouse([IntPtr]$hwnd, [uint32]$edgePid, [int]$x, [int]$y, [bool]$isRight) {
  Assert-Mine $hwnd $edgePid
  $lparam = [IntPtr](($y -shl 16) -bor $x)
  $down = if ($isRight) { 0x204 } else { 0x201 }
  $up = if ($isRight) { 0x205 } else { 0x202 }
  $flag = if ($isRight) { 2 } else { 1 }
  [void][SweepInput]::PostMessageW($hwnd, 0x200, [IntPtr]0, $lparam)
  Start-Sleep -Milliseconds 100
  [void][SweepInput]::PostMessageW($hwnd, $down, [IntPtr]$flag, $lparam)
  Start-Sleep -Milliseconds 100
  [void][SweepInput]::PostMessageW($hwnd, $up, [IntPtr]0, $lparam)
}

function Send-Escape([IntPtr]$hwnd, [uint32]$edgePid) {
  Assert-Mine $hwnd $edgePid
  [void][SweepInput]::PostMessageW($hwnd, 0x100, [IntPtr]0x1B, [IntPtr]1)
  Start-Sleep -Milliseconds 50
  [void][SweepInput]::PostMessageW($hwnd, 0x101, [IntPtr]0x1B, [IntPtr]1)
}
