# Finds the windows of a process by its pid (never by title or name) and captures
# them with PrintWindow (never the screen). Dot-sourced by capture.ps1 and uia.ps1,
# which run in Windows PowerShell 5.1, and by the popup sweep
# (tools/sweep/Window.ps1), which runs in PowerShell 7: the C# stays at version 5,
# and draws nothing, because the two need different references for System.Drawing.

Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class ProcessWindow {
  const int PerMonitorAwareV2 = -4;
  const int ClassNameLimit = 256;
  delegate bool EnumProc(IntPtr hwnd, IntPtr data);
  [DllImport("user32.dll")]
  static extern bool EnumWindows(EnumProc visit, IntPtr data);
  [DllImport("user32.dll")]
  static extern bool IsWindowVisible(IntPtr hwnd);
  [DllImport("user32.dll")]
  static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
  [DllImport("user32.dll")]
  public static extern bool PrintWindow(IntPtr hwnd, IntPtr deviceContext, uint flags);
  [DllImport("user32.dll")]
  static extern bool SetProcessDpiAwarenessContext(IntPtr context);
  [DllImport("user32.dll")]
  static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint processId);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)]
  static extern int GetClassName(IntPtr hwnd, StringBuilder name, int count);
  public struct RECT {
    public int L, T, R, B;
    public int Width { get { return R - L; } }
    public int Height { get { return B - T; } }
  }
  public static void UsePhysicalPixels() {
    SetProcessDpiAwarenessContext(new IntPtr(PerMonitorAwareV2));
  }
  public static uint OwnerOf(IntPtr hwnd) {
    uint processId;
    GetWindowThreadProcessId(hwnd, out processId);
    return processId;
  }
  // Every visible window of the process, the topmost first.
  public static List<IntPtr> Of(uint owner) {
    var found = new List<IntPtr>();
    EnumWindows((hwnd, data) => {
      if (OwnerOf(hwnd) == owner && IsWindowVisible(hwnd)) {
        found.Add(hwnd);
      }
      return true;
    }, IntPtr.Zero);
    return found;
  }
  public static string ClassName(IntPtr hwnd) {
    var name = new StringBuilder(ClassNameLimit);
    GetClassName(hwnd, name, ClassNameLimit);
    return name.ToString();
  }
  public static RECT Rect(IntPtr hwnd) {
    RECT rect;
    GetWindowRect(hwnd, out rect);
    return rect;
  }
}
'@
# Before any rectangle is read: the ones read earlier would be scaled.
[ProcessWindow]::UsePhysicalPixels()

[uint32] $renderFullContent = 2
[string] $panelWindowClass = 'WinUIDesktopWin32WindowClass'

# The panel's own window. Windows gives the process small windows too (a text
# input indicator, for one), and may list them first.
function Find-PanelWindow {
  [OutputType([IntPtr])]
  param([Parameter(Mandatory)][uint32] $ProcessId)
  [IntPtr[]] $found = @([ProcessWindow]::Of($ProcessId) | Where-Object {
      [ProcessWindow]::ClassName($_) -eq $panelWindowClass
    })
  if ($found.Count -eq 0) {
    throw 'the panel has no window'
  }
  return $found[0]
}

# The window as PrintWindow draws it, the frame and the caption included.
function Get-WindowBitmap {
  [OutputType([System.Drawing.Bitmap])]
  param([Parameter(Mandatory)][IntPtr] $Hwnd)
  $rect = [ProcessWindow]::Rect($Hwnd)
  [System.Drawing.Bitmap] $bitmap = [System.Drawing.Bitmap]::new($rect.Width, $rect.Height)
  [System.Drawing.Graphics] $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
  [IntPtr] $deviceContext = $graphics.GetHdc()
  [void][ProcessWindow]::PrintWindow($Hwnd, $deviceContext, $renderFullContent)
  $graphics.ReleaseHdc($deviceContext)
  $graphics.Dispose()
  return $bitmap
}
