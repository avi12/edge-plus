# Every popup the sweep opens: where to click and what its top line should be.
# Dot-sourced by Sweep-Popups.ps1.

# Main window 1200x800 at 100,100, the layout the toolbar below is read from
# (a profile with the vertical tabs off): the ⋯ button, the favorites button,
# the profile button, the site-info icon, a tab and the page.
[int]$menuButtonX = 1073
[int]$favoritesButtonX = 1001
[int]$profileButtonX = 1037
[int]$siteInfoButtonX = 99
[int]$toolbarY = 60
[int]$tabX = 150
[int]$tabY = 20
[int]$pageX = 600
[int]$pageY = 400
# Rows of the ⋯ menu (client y, near the left edge of its window).
[int]$menuItemX = 100
[int]$tabGroupsY = 329
[int]$downloadsY = 361
[int]$extensionsY = 393
[int]$screenshotY = 569
[int]$moreToolsY = 633
[int]$helpY = 713

function New-Popup([string]$name, [Step[]]$steps, [string[]]$windows, [TopLine[]]$expected) {
  $popup = [Popup]::new()
  $popup.Name = $name
  $popup.Steps = $steps
  $popup.WindowNames = $windows
  $popup.Expected = $expected
  return $popup
}

$overflow = [Step]::Click($menuButtonX, $toolbarY)
$catalogue = [Popup[]]@(
  (New-Popup 'overflow menu' @($overflow) @('overflow menu') @([TopLine]::Line))
  (New-Popup 'overflow > More tools' @($overflow, [Step]::Wait(2), [Step]::ClickPopup(0, $menuItemX, $moreToolsY)) @('overflow menu', 'More tools') @([TopLine]::Line, [TopLine]::Line))
  (New-Popup 'overflow > Tab groups' @($overflow, [Step]::Wait(2), [Step]::ClickPopup(0, $menuItemX, $tabGroupsY)) @('overflow menu', 'Tab groups') @([TopLine]::Line, [TopLine]::Line))
  (New-Popup 'overflow > Extensions' @($overflow, [Step]::Wait(2), [Step]::ClickPopup(0, $menuItemX, $extensionsY)) @('overflow menu', 'Extensions') @([TopLine]::Line, [TopLine]::Line))
  (New-Popup 'overflow > Help and feedback' @($overflow, [Step]::Wait(2), [Step]::ClickPopup(0, $menuItemX, $helpY)) @('overflow menu', 'Help and feedback') @([TopLine]::Line, [TopLine]::Line))
  (New-Popup 'overflow > Downloads' @($overflow, [Step]::Wait(2), [Step]::ClickPopup(0, $menuItemX, $downloadsY)) @('downloads flyout') @([TopLine]::NoLine))
  (New-Popup 'overflow > Screenshot' @($overflow, [Step]::Wait(2), [Step]::ClickPopup(0, $menuItemX, $screenshotY)) @('capture toolbar') @([TopLine]::Line))
  (New-Popup 'tab context menu' @([Step]::RightClick($tabX, $tabY)) @('tab context menu') @([TopLine]::Line))
  (New-Popup 'page right-click menu' @([Step]::RightClick($pageX, $pageY)) @('page context menu') @([TopLine]::Line))
  (New-Popup 'favorites flyout' @([Step]::Click($favoritesButtonX, $toolbarY)) @('favorites flyout') @([TopLine]::NoLine))
  (New-Popup 'profile bubble' @([Step]::Click($profileButtonX, $toolbarY)) @('profile bubble') @([TopLine]::NoLine))
  (New-Popup 'site-info bubble' @([Step]::Click($siteInfoButtonX, $toolbarY)) @('site-info bubble') @([TopLine]::NoLine))
)
