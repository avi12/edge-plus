# The Win32 calls the sweep makes, and input posted only to windows of the test
# Edge. Dot-sourced by Sweep-Popups.ps1.

Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Collections.Generic; using System.Drawing; using System.Drawing.Imaging;
using System.Runtime.InteropServices; using System.Text;
public static class SweepWin {
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc p, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder n, int c);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern uint RegisterWindowMessageW(string s);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr c);
  public struct RECT { public int L, T, R, B; }
  public static void Dpi() { SetProcessDpiAwarenessContext(new IntPtr(-4)); }
  public static uint PidOf(IntPtr h) { uint p; GetWindowThreadProcessId(h, out p); return p; }
  public static List<IntPtr> Of(uint owner) {
    var l = new List<IntPtr>();
    EnumWindows((h, x) => { if (PidOf(h) == owner && IsWindowVisible(h)) l.Add(h); return true; }, IntPtr.Zero);
    return l;
  }
  public static string Cls(IntPtr h) { var s = new StringBuilder(256); GetClassName(h, s, 256); return s.ToString(); }
  public static int[] Size(IntPtr h) { RECT r; GetWindowRect(h, out r); return new[] { r.R - r.L, r.B - r.T }; }
  public static string TopRowMiddle(IntPtr h, string path) {
    RECT r; GetWindowRect(h, out r);
    using (var b = new Bitmap(r.R - r.L, r.B - r.T)) {
      using (var g = Graphics.FromImage(b)) { var dc = g.GetHdc(); PrintWindow(h, dc, 2); g.ReleaseHdc(dc); }
      b.Save(path, ImageFormat.Png);
      var c = b.GetPixel(b.Width / 2, 0);
      return string.Format("{0:x2}{1:x2}{2:x2}", c.R, c.G, c.B);
    }
  }
}
'@
[SweepWin]::Dpi()

function Get-Popups([uint32]$edgePid, [IntPtr]$main, [IntPtr[]]$known) {
  [SweepWin]::Of($edgePid) | Where-Object {
    $isPopup = $_ -ne $main -and [SweepWin]::Cls($_) -eq $script:MainClass -and $known -notcontains $_
    $isPopup
  } | Sort-Object { $size = [SweepWin]::Size($_); -($size[0] * $size[1]) }
}

function Assert-Mine([IntPtr]$hwnd, [uint32]$edgePid) {
  $owner = [SweepWin]::PidOf($hwnd)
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
  [void][SweepWin]::PostMessageW($hwnd, 0x200, [IntPtr]0, $lparam)
  Start-Sleep -Milliseconds 100
  [void][SweepWin]::PostMessageW($hwnd, $down, [IntPtr]$flag, $lparam)
  Start-Sleep -Milliseconds 100
  [void][SweepWin]::PostMessageW($hwnd, $up, [IntPtr]0, $lparam)
}

function Send-Escape([IntPtr]$hwnd, [uint32]$edgePid) {
  Assert-Mine $hwnd $edgePid
  [void][SweepWin]::PostMessageW($hwnd, 0x100, [IntPtr]0x1B, [IntPtr]1)
  Start-Sleep -Milliseconds 50
  [void][SweepWin]::PostMessageW($hwnd, 0x101, [IntPtr]0x1B, [IntPtr]1)
}
