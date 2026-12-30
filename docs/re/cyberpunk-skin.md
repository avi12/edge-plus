# The Cyberpunk skin: frames, title font, omnibox frame

Pinned build **156.0.4314.58** (PDB `03775A411C2857584C4C44205044422E1`). Every
RVA below is in `app/dll/src/edge/offsets.h`; this page is the evidence.

What the kit (the Cyberpunk UX kit's `README.md`, `primitives.css`,
`controls.css`) asks for, and where it stands in Edge's browser UI:

| Element | Status | Where |
|---|---|---|
| 2px frame on the selected tab (red dark, ink light) | done | `chrome/tabs/tab_frame.h` |
| 2px idle frame on other tabs (teal dark, slate light) | done | `chrome/tabs/tab_frame.h` |
| Mono tab titles (Share Tech Mono, else Consolas) | done | `chrome/tabs/tab_font.h` |
| Omnibox framed like a text field (idle line colour) | done, 1px | `chrome/toolbar/omnibox_frame.h` |
| Uppercase titles | feasible, not done | see "Next" |
| Letter-spacing on titles | not feasible | `gfx::RenderText` has no tracking |
| Near-sharp omnibox corners | feasible, not done | see "Next" |
| A colour id that outlines the selected vertical tab | none on this build | see below |

All of it rides `tab_shape::g_isCyberpunkSkinOn`; off is Edge's own look. The
colours are `cyberpunk_skin.h`'s (`FramesFor`, `FieldFrameFor`,
`TitleFontFamilyFor`), tested in `test/theme/skin/cyberpunk_skin_test.cpp`.

## 0. The rest of the browser: colour roles by name (157.0.4341.42)

Beyond the tabs, the skin takes over ~230 of Edge's colours (menus, bubbles,
dialogs, fields, buttons, checkboxes, switches, links, the toolbar's icons, the
omnibox, tooltips, the focus ring) and gives each the kit's role for it
(`theme/skin/cyberpunk_palette.h`, the kit's `controls.css` / `primitives.css`
tokens: ink and cyan write, teal draws idle lines, red marks, amber labels; in
light ink writes and cyan only fills; nothing floating is a cyan fill). The
ids are Edge's own `ui::ColorId`s, answered in the `ColorProvider::GetColor`
hook (`colour_detours.h h_getuicolor`) by an array read.

**Ids are found by name, at run time.** msedge.dll keeps the name of every
colour id in tables of 16-byte entries `{const char* name, uint64 id + 1}`
(Chromium's stringised `kColor...` list plus Edge's `kColorEdge...`; 3,816
names in 157, in three runs, sorted by id). `chrome/colours/colour_ids.h` scans
the image's read-only pages for entries whose pointer reaches a `kColor` string
and whose second word is id-shaped, then places `colour_roles.h`'s names. No id
is written into the DLL, so an Edge update needs no new number; a name an
update drops is logged (`[colours] this Edge has no ...`). The scan reads only
pages `VirtualQuery` reports committed and readable, and bounds every pointer
by subtraction: a pointer test that wraps at the top of the address space
crashed Edge's browser process while this was written.

Chromium's own `ui/color/color_id.h` (tag 157.0.8103.77) lines up with Edge's
ids only up to Edge's first insertions (`kColorMenuBackground` is 369 there,
370 in Edge), so Edge's table, not Chromium's header, is the source.

**Live repaint.** Views read a colour when their theme changes, so turning the
skin on repaints nothing by itself. The panel's switch is followed by the theme
re-apply, which notifies every view; a script's switch (`kForceCyberpunkSkin`)
asks the default theme again to the same effect (`control/appearance.h NotifyColoursChanged`).

**Tools** (channel codes, a script's): `kDumpColours` (904) logs the provider's
answer for every id; `kTraceColours` (906, lParam 1 then 0) logs which ids the
UI read, by name; `kForceSkinTone` (905, lParam 1 light, 2 dark) stands in for
the theme's tone.

**Left out on purpose:** the tab strip's ids (section 1 owns them), the frame,
the toolbar's and omnibox's fills when a theme sets them, and every
`kColorWeb...` id (a web page's own form controls and scrollbars).

**Verified** in a throwaway Edge on a desktop of its own (so the dev panel's
injector, which only enumerates the input desktop, never loads its DLL beside
the test one), Edge's Appearance set to light, then dark
(`browser.theme.color_scheme2` 1 / 2 in the profile's Preferences): the app
menu, the toolbar icons, the omnibox frame and the focus ring, in both tones,
captured with PrintWindow.

**Not done, and why:**

| Kit element | Status |
|---|---|
| Near-sharp / chamfered corners on the omnibox, menus, buttons, bubbles | not done: a corner radius is a layout metric, and its function has no symbol on 157 (no PDB) |
| Notched switch, chevron radio, segmented slider shapes | colours only: those are views Edge draws itself |
| Mono and sans fonts beyond the tab titles | not done: a font is set per view, as section 2 does for tab titles |
| Edge's own WebUI pages (edge://settings, new tab) | their colours come from the same provider, so the roles apply where a page reads a mapped id; not checked page by page |
| Glow, scan sweep, LED | no counterpart in native views |

## 1. Tab frames: Edge's own stroke, handed a width and a colour

No new painting. Edge already strokes the **active** tab:

`EdgeTabStyleViews::PaintTabBackground` (`0x27d8cae`) after the fill:

```
27d8d08: call views::Widget::ShouldPaintAsActive
27d8d10: xor  edx,0B13h            ; ui id 0xb12 active / 0xb13 inactive
27d8d19: call ui::ColorProvider::GetColor
27d8d1e: mov  ebp,eax              ; the stroke colour
...
27d8d8f: mov  rdx,rsi ; canvas
27d8d92: mov  r8d,ebp
27d8d95: call EdgeTabStyleViews::PaintBackgroundStroke
```

`EdgeTabStyleViews::PaintBackgroundStroke(this, canvas, SkColor)` (`0x27d8ffa`):

```
27d9036: mov rcx,[rcx+10h]          ; the tab (Tab base of the EdgeTab)
27d903d: mov rax,[rax+28h]          ; EdgeTab::IsActive (vtable 0x1177a720 +0x28)
27d9047: test al,al / je return
27d904f: mov rcx,[rax+548h]         ; the tab's controller (EdgeTabStrip's TabSlotController)
27d9059: mov rax,[rax+280h]         ; TabStrip::GetStrokeThickness
27d9066: test eax,eax / jne 0x475647c (the stroke)
```

The cold part (`0x475647c`) is Chromium's stroke: `ScopedCanvas`, `FlipIfRTL`,
`UndoDeviceScaleFactor`, a `cc::PaintFlags` with the colour (`SkRGBA4f::FromColor`),
`kStroke_Style` (`or eax,40h` in the style bits) and width `thickness * scale`,
then `GetPath(kBorder = 1)` and `gfx::Canvas::DrawPath`.

Why Edge never strokes a vertical tab: `TabStrip::GetStrokeThickness`
(`0x26edbc0`; `EdgeTabStrip` keeps it in its `TabSlotController` vtable
`0x11741b10` at `+0x280`) returns `BrowserView::ShouldDrawTabStrokes`, which
returns false whenever `BrowserView::ShouldDrawVerticalTabStrip`. Every row of
the vertical list still goes through `PaintTabBackground` and so through
`PaintBackgroundStroke` (its other branch only picks the overline colour).

So two value-only hooks frame the selected tab, the only one the kit's tab
control (`controls.css` `.c-tabs`) frames:

- `PaintBackgroundStroke`: with the skin on, for the active tab, swap the
  colour argument for the accent and set the width for the length of the call.
- `TabStrip::GetStrokeThickness`: that width while a frame is stroked, Edge's
  answer otherwise (so nothing else that asks changes).

Framing the idle tabs too (an earlier cut of the skin) took a third:
`EdgeTab::IsActive` (`0x1084810`, 15 bytes: `cmp byte [rcx+930h],0`,
`je Tab::IsActive`, `xor eax,eax; ret`), answered yes once for an idle tab, for
`PaintBackgroundStroke`'s first question only; `GetPath` asks again and hears
the truth. An idle row's border runs along its bounds, which clip the stroke's
outer half, so it needed twice the width.

The stroke goes along `GetPath`'s border, which `tab_shape.h` already squares,
so the frame follows the outline with no extra work.

The tone (dark or light) is `skin_tone.h`'s: the theme pack's, recorded when
`colour_detours.h` reads its colours, else Windows' light or dark (Edge's own theme has
no pack).

**Runtime finding: an idle vertical row clips half its stroke.** Measured at
5 DIP: the selected row's border path is inset (all five pixels inside, on
every side); an idle row's runs along the row's bounds (the outer half
clipped, on every side). Horizontal tabs are not clipped. A horizontal
selected tab's border is open at the bottom, as Edge draws it.

**The 0xc19 / 0xc1a ids** (`kColorEdgeVTabOutlineSelected*` in an old build):
no `mov edx, 0C19h` exists in this image, and the one `mov edx, 0C1Ah` is in
`ManagedUserProfileNoticeHandler`, so they are gone or renumbered; the earlier
"no ui id outlines the selected vertical tab" stands. The stroke above is the
route instead.

Crash risk: low. Nothing of ours paints; Edge's own stroke runs with Edge's own
flags and path. The one-shot "is active" flag is cleared after the call whatever
happened, so it cannot leak into a later question.

## 2. Tab titles in the kit's mono

`Tab::Tab` (`0x27cbaee`) builds the title as a `TabTitle` (a `views::Label`,
vtable `0x118542c0`) and stores it at `Tab + 0x950`
(`27cbd84: mov [rsi+950h],rbx`); `Tab::UpdateForegroundColors` inks the same
field. Its font is set **once**: `EdgeTab::EdgeTab` (`0x27ca680`), only when
`EdgeTabStyle::IsTokenizedTabStyleEnabled`, calls
`TypographyProvider::GetFont(0x14, 0x1000)` and the label's `SetFontList`
virtual (`[vtable+398h]`); otherwise the label keeps its default font. Nothing
sets it again (`Tab::ActiveStateChanged` here does not), and
`EdgeTabStyleViews`' own three `FontList`s (`+0x18/+0x20/+0x28`, weights
400/600/700 off `Label::GetDefaultFontList`) are not handed to the title.

So `tab_font.h` sets it itself, from `EdgeTabStyleViews::PaintTab`
(`0x27d88f0`, every tab, every row): compare the label's current font
(`Label + 0x398` is its `RenderText`, whose `FontList` is at `+0x48`, as
`Label::SetFontList` and `Label::EdgeUpdateFontList` read them) with ours by
impl pointer, and if it differs call the label's `SetFontList` virtual (slot
`0x398`, `views::Label::SetFontList` in `TabTitle`'s vtable too). Off puts back
a copy of Edge's own title font (`FontList` copy ctor `0x1016482`).

Our font: `gfx::Font::Font(const std::string&, int)` (`0x26aa68c`, a
`scoped_refptr<PlatformFont>`) then `gfx::FontList::FontList(const Font&)`
(`0x2b3b05e`), at `FontList::GetFontSize` (`0x104b740`) of Edge's font. The
family string is a libc++ short string built by hand: 23 chars then the size
byte, top bit clear, the layout `TabTitle::TabTitle` reads a `u16string` in
(`movsx rax, byte [rdi+17h]; test; jns` -> inline). Both families fit (a
`static_assert`), so no heap is involved. Share Tech Mono is used when GDI
finds it installed, else Consolas.

Crash risk: low to moderate. The swap runs during the parent tab's paint;
`SetFontList` only invalidates layout and schedules a paint, so the next frame
lays the title out in the new font. The font objects are kept for the
process's life (a few bytes, never freed), so a label never holds a dangling
font after this DLL unloads.

## 3. The omnibox frame

`LocationBarView::RefreshBackground` (`0x2840812`) picks the omnibox fill
(ui ids `0x822`/`0x823`, or `0xbc1`, `0x904`, `0xbc3`) and a stroke colour
that stays 0 unless the `kOmniboxLocationBarStrokeAndHoverRefresh` feature is
on (then `0xbc5` -> `0xbc6` with the hover), and hands both to
`LocationBarView::EdgeCreateRoundRectBackground(this, out, bg, stroke,
SkBlendMode = 3, antialias, shouldBorderScale)` (`0x2840e8a`). With a stroke it
builds `Painter::CreateRoundRectWith1PxBorderPainter`, without one
`CreateSolidRoundRectPainter`. `omnibox_frame.h` hands it the idle line colour
for the call from `RefreshBackground` only (return address `0x28409b6`; the
other caller is the popup's `TopBackgroundView::OnThemeChanged`).

Limits: the border is 1px (the painter's), not the kit's 2px; and the
background is rebuilt only on focus, hover and theme changes, so the skin's
switch shows on the omnibox at the next of those (switched from the panel,
the theme re-apply does it).

## Menu border: the red line on the top edge (157.0.4341.42)

A menu's border is `views::BubbleBorder`'s: a 1px line (kColorBubbleBorder,
`kColorBubbleBorderWithShadow`) painted one pixel inside the insets the border
reports. Measured on a PrintWindow of the tab context menu (389x508, skin on,
dark): the line is at x=11 and x=377 (body from x=12), and one row under the
body at the bottom, but the window's top inset is 0, so the line fell at y=-1
and was clipped. Skin off, Edge's menu has no line and the same layout.

Found from the colour reads: a trace of the colour provider's return address for
ids 0xfc and 0x2c5 gave `0x5477d7b` / `0x5477d88`, inside the paint function at
`0x5477b40` (it reads those ids after drawing the shadow). That function is
slot 1 of three vtables (`0x119fbe38`, `0x119fbe78`, `0x119fbeb8`); slot 2 is
`GetInsets`:

- `0x3322550` the base: `[this+0x60]` set returns the explicit insets at
  `+0x50`; otherwise the shadow margins (helper `0x33225c8`, which calls
  `0x3322700` for the blur region) less the line's 1px per side, saturating.
  A menu's shadow margin on top is 1, so the answer is 0.
- `0xa0aa600` and `0xffb87d0` are subclasses that call it and then adjust.

`menu_border.h` hooks `0x3322550` (value only): with the skin on and a
**context menu** open, a top under 1 becomes 1 (`menu_border_insets.h`); Edge's
answer otherwise. MenuController sizes the window from the insets, so the window
is one row taller and the line is drawn at y=0.

Only a context menu gets it. A popup that hangs from a toolbar button (the
overflow menu, a flyout) meets the toolbar on its top edge, where no outline
belongs. `MenuController`'s `state_.context_menu` (`+0x68`, the `context_menu`
argument `Run` stores at `0xb606970`: `mov [rcx+68h],r9d`) tells them apart:
found by diffing controller bytes, it is 1 for the tab menu and the page
right-click and 0 for the overflow menu (`edge::IsContextMenuOpen`).

**Verified** (throwaway Edge 157.0.4341.42, skin forced on, dark; row 0 at
x=200): the tab context menu and the page right-click are `#f72944` (before:
`#05080c`; 508 -> 509 high); the overflow menu stays `#05080c` (812 high) and the
favorites flyout stays `#05080c` (384x678); x=11 is `#f72944` on all of them;
skin off is unchanged (508 high, row 0 `#242424`). Not driven: the Extensions
flyout (the test profile has no extensions), submenus, RTL.

**The same line on floating bubbles.** The web-capture toolbar (Screenshot, the
pill with Capture area / Capture screen area / Capture full page, and Copy /
Save / Markup after a capture) is a plain BubbleBorder too and lost its top line
the same way (542x70, row 0 `#05080c`). The line should occupy room like a CSS
border, so the hook gives every border the pixel and keeps Edge's answer only
where the top meets the toolbar. Two cases, because a menu's border does not
say what hangs it:

- **A menu is open** (`edge::IsMenuOpen`): the line is wanted for a context
  menu only (`state_.context_menu` above). Every menu border (overflow, tab
  menu, page right-click) carries 16 in its arrow, so the arrow cannot tell them
  apart.
- **No menu**: the border's **arrow**, an int at `+0x10`
  (`BUBBLEBORDER_arrow`), decides. Dumping the border of each popup (a hook that
  logged `+0x08..+0x68` of every `GetInsets` call): profile, favorites and
  add-favorite bubbles = 1 (`TOP_RIGHT`), site-info = 0 (`TOP_LEFT`), the
  capture toolbar = 10. These follow Chromium's `BubbleBorder::Arrow` order
  (`TOP_LEFT`, `TOP_RIGHT`, ..., `TOP_CENTER` = 8, `LEFT_CENTER` = 10). A top
  arrow (0, 1, 8) means the bubble hangs under its anchor: no line. Anything
  else floats and gets it. `WantsTopLine` in `menu_border_insets.h` is that
  decision, unit-tested.

Side effects of the general rule: any other unanchored bubble border outside a
menu (e.g. the 524x364 first-run window the throwaway profile shows) is one row
taller, with the line on its top.

**Verified** (throwaway Edge 157.0.4341.42, skin forced on, dark; row 0 at the
window's middle column): capture toolbar `#f72944` (542x71; before `#05080c`,
542x70); tab context menu `#f72944`; overflow menu `#05080c` (526x812), favorites
flyout `#05080c` (384x678), profile bubble `#05080c` (342x372), site-info bubble
`#05080c` (438x404); skin off, capture toolbar 542x70 with row 0 `#242424`. Not
driven: the Extensions flyout (no extensions in the profile), the Copy / Save /
Markup pill after a capture, `TOP_CENTER` (8, from Chromium's enum), RTL.

**The rule, final.** One principle, like a CSS border: every border gets the
1px line on its top edge, except a bubble hung from an anchor directly above it
(arrow 0, 1 or 8). Menus (top-level, submenu, context) all have the arrow-less
16, so all get the line; the context-menu gate above (`state_.context_menu`)
was tried and dropped, and so was a submenu discriminator (the controller's
`pending_state_` holds a count of open menu levels at `+0xb8`: 0, 1 for the
root alone, 2 with a submenu; it was readable but a menu's border cannot be
told from the root's by it, since the root's border is asked for again while
the submenu is open). `WantsTopLine(arrow)` in `menu_border_insets.h` is the
whole rule, unit-tested on a table of arrows. This supersedes the
"context menu only" and "menu open" paragraphs above. Sweep result (skin on,
dark, top row at the middle column): ⋯ menu and its More tools, Tab groups,
Extensions and Help and feedback submenus, tab and page context menus, capture
toolbar and the first-run window `#f72944`; downloads flyout, favorites flyout,
profile and site-info bubbles `#05080c`. Not driven: an extension popup (no
extensions in the profile), the bookmarks bar menu (no bookmarks), skin off.

**Sweep.** `tools/Sweep-Popups.ps1` checks the rule on a catalogue of popups
(⋯ menu and its submenus, tab and page context menus, favorites, profile,
site-info, downloads, capture toolbar): in a throwaway Edge with the skin forced
on it opens each, PrintWindows every window of the test pid, and prints name,
size, top-row colour, expectation and PASS/FAIL; a window the catalogue does not
name is UNKNOWN. Run it on a desktop of its own when `bun run dev` is running
(that injects into every Edge): `pwsh tools\Sweep-Popups.ps1`, `-Only
overflow_menu` for one row. Captures land in `app/dll/out/shots-re/sweep-*.png`.

## Info bars and dialog buttons (159.0.4402.78)

An info bar ("... started debugging this browser") is an `InfoBarView`: a solid
background on a layer of its own, which `ApplyRounderCornerIfNeeded` (`0x101af116`)
rounds, inside a thin outline that `InfoBarContainerView::OnPaintBorder` (cold part
`0x89870c8`) strokes. Its colours were the kit's already, by name. The shape:

- The layer's radius is asked of `EdgeLayoutProvider::GetCornerRadiusMetric`
  (`0x10a0960`, vtable slot 7) as kind 27; only the info bar asks for that one. A
  `views::MdTextButton` asks for kind 2 as it is made and keeps the answer (view
  `+0x70c`), with its focus ring's. The skin answers 0 for both (`square_corners.h`).
- The outline takes `AppLayerStyle::GetRoundedCornerRadius` (`0x2bda3e2`), which the
  page's frame takes too, so it is squared by the return address of its
  `SkRRect::setRectXY` call. Its colour is ui id 3040, whose name this build does not
  carry; the skin makes it the frame's.

A button that is on screen as the skin is switched keeps its corners until Edge makes
it anew. [run]

## Read Aloud's bar and "Voice options" (159.0.4402.78)

Both are WebUI (`edge://read-aloud-bar/bar` and `/pane`) drawn from `--smtc-*`
properties inside shadow roots. `read_aloud_skin.h` is one style sheet with both tones:
the page's `prefers-color-scheme` is its window's, so nothing has to be told of a
change. `page_skin.h` puts it in every shadow root, as for Create a remix's pages. It is
handed over as a page asks for its handler (`h_create_page_handler`) and as the skin is
switched; off, the pages have no style of ours left. The pages' own sheets are adopted
ones, which come after a `<style>`, hence the `!important`s. A Windows contrast theme
keeps the pages' own shapes. [run]

## Runtime verification

Throwaway Edge only: own `--user-data-dir` and LOCALAPPDATA under
`app/dll/out/re-cyber-<ticks>/`, selected and killed by that marker, a copy of
the DLL as `edgeplus-split-re-<ticks>.dll` whose unload event name was patched
to a private one (the session-wide `Local\edgeplus-split-unload` was being
signalled by others within seconds of each load), skin forced by channel code
908, PrintWindow captures in `app/dll/out/shots-re/`:

- `frame-vertical-dark.png`: vertical list, red frame on the selected row, teal
  on the idle rows, both 2px, following the cut corner
- `frame-horizontal-dark.png`, `final-horizontal.png`: horizontal strip
- `frame-vertical-skin-off.png`: skin off, Edge's own look
- `font-vertical-dark-zoom.png`: titles in Share Tech Mono
- `font-toggle-strip.png`: skin on, off (through the config), on again: frames
  and font follow live
- `omnibox-preconfig-zoom.png`: the omnibox's 1px teal frame

These captures read at about 40% brightness everywhere (white text comes out
`#646464`): the throwaway window was never in front, and its frame is captured
mid fade. The frame pixels are the exact colours at the same scale
(`#63101b` = `#f72944` x 0.4, `#003030` = `#007979` x 0.4).

Not driven: a light theme (no theme in the throwaway; the light colours are
unit-tested), hover, a split group's tabs, RTL.

## Next

- **Uppercase titles**: hook `views::Label::SetText` (`0x110a570`, slot
  `0x3a8`) for labels whose vtable is `TabTitle`'s (`0x118542c0`) and pass an
  uppercased copy (`LCMapStringEx(LCMAP_UPPERCASE)` over the UTF-16). A live
  switch then needs the original titles back: `EdgeTab::data` (`0x1194800`,
  vtable `+0x38`) holds them, at an offset still to read.
- **Letter-spacing**: not available. `gfx::RenderText` lays text out with no
  tracking setting; faking it would mean drawing the title ourselves.
- **Omnibox at 2px / near-sharp corners**: the 1px is
  `CreateRoundRectWith1PxBorderPainter`'s; 2px needs another painter (a paint
  hook, not recommended). The radius is `LocationBarView::EdgeComputeBorderRadius`
  (`0x2840f9e`, also `GetBorderRadius`), an `int` return, a safe hook if wanted.
- **Section-label amber / red accent stub**: no candidate in the browser chrome
  the skin touches (the vertical list has no section labels on this build);
  left out.
