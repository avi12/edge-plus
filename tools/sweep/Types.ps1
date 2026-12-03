# The popup sweep's enums, timings and records. Dot-sourced by Sweep-Popups.ps1.

# The channel codes the DLL's control window takes (src/split/control.h).
enum ControlCode {
  SkinOn = 908
  Theme = 905
  Verbose = 906
}

enum StepKind {
  ClickMain
  RightClickMain
  ClickPopup
  Wait
}

# What the rule says of a popup's top edge.
enum TopLine {
  Line
  NoLine
}

enum Verdict {
  Pass
  Fail
  Unknown
}

# The skin's colours in dark: the line, and the menu's own ground it replaces.
[int]$script:LineRedMinimum = 0xC0
[int]$script:LineGreenMaximum = 0x60
[int]$script:EdgeStartSeconds = 3
[int]$script:PopupSettleMilliseconds = 2500
[int]$script:SubmenuSettleMilliseconds = 3000
[string]$script:MainClass = 'Chrome_WidgetWin_1'

class Step {
  [StepKind]$Kind
  [int]$X
  [int]$Y
  [int]$Rank
  [double]$Seconds

  static [Step] Click([int]$x, [int]$y) {
    $step = [Step]::new()
    $step.Kind = [StepKind]::ClickMain
    $step.X = $x
    $step.Y = $y
    return $step
  }

  static [Step] RightClick([int]$x, [int]$y) {
    $step = [Step]::new()
    $step.Kind = [StepKind]::RightClickMain
    $step.X = $x
    $step.Y = $y
    return $step
  }

  # Click inside the Rank-th popup, largest first.
  static [Step] ClickPopup([int]$rank, [int]$x, [int]$y) {
    $step = [Step]::new()
    $step.Kind = [StepKind]::ClickPopup
    $step.Rank = $rank
    $step.X = $x
    $step.Y = $y
    return $step
  }

  static [Step] Wait([double]$seconds) {
    $step = [Step]::new()
    $step.Kind = [StepKind]::Wait
    $step.Seconds = $seconds
    return $step
  }
}

class Popup {
  [string]$Name
  [Step[]]$Steps
  # One per popup window the steps leave open, largest first.
  [string[]]$WindowNames
  [TopLine[]]$Expected
}

class Row {
  [string]$Popup
  [string]$Size
  [string]$TopRow
  [string]$Expected
  [string]$Verdict
}
