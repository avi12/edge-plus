// rva_split_close.h — closing one pane of a grown split, the dividers, the 2-pane-only CHECK sites, the tab list.
#pragma once
#include <cstdint>

namespace edgeplus::edge155::rva {
// --- closing one pane of a grown split (docs/re/close-pane.md) ---
// Edge's X: ControlButtons::HandleButtonClick(bar, Button*). For pane 2+ it
// calls SplitWindowController::HideSplitView(true), which closes the split's
// LAST tab (not the clicked one), and closing any member dissolves the split.
inline constexpr uintptr_t ControlButtons_HandleButtonClick = 0xfcdea90;
// ControlButtons::ToggleContextMenu(bar, ...): the ⋯ of a pane's hover bar. It
// builds a SplitTabMenuModel that only knows "first pane or not", so the pane
// whose ⋯ was clicked is remembered here.
inline constexpr uintptr_t ControlButtons_ToggleContextMenu = 0xfcdeac0;
// The bar's ⋯ menu: SplitWindowControlMenu. BuildMenuModel(this) builds a
// ui::SimpleMenuModel (kept at this+0x10, delegate this+8) and RETURNS it, and
// Run passes the return value to PopulateMenu(this, MenuItemView* root, model),
// which creates one item view per model item, so an item removed from the
// model first never shows. ExecuteCommand(this, int id, int flags) switches on
// off::ControlMenuCommand; IsCommandIdEnabled returns true above 5.
inline constexpr uintptr_t SplitWindowControlMenu_BuildMenuModel = 0xfce0dd0;
inline constexpr uintptr_t SplitWindowControlMenu_PopulateMenu = 0xfce0d9e;
inline constexpr uintptr_t SplitWindowControlMenu_ExecuteCommand = 0xfce0e90;
// ShouldExecuteCommandWithoutClosingMenu(this, int id, const ui::Event&) ->
// bool, `return id == 6`. Identical-code-folded: the SAME function serves
// other menus (e.g. EdgeDownloadsBtrItemContextMenu::IsItemForCommandIdDynamic),
// so a detour must pass every id but its own straight through.
inline constexpr uintptr_t SplitWindowControlMenu_ShouldExecuteWithoutClosing =
    0xfce0ed0;
// gfx::VectorIcon data the ⋯ row's arrows reuse (Edge's own arrow icons).
inline constexpr uintptr_t Icon_ArrowUp = 0x12e38d18;    // kArrowUpIcon
inline constexpr uintptr_t Icon_ArrowDown = 0x12e38ce0;  // kArrowDownIcon
// ← and → are kArrowUpIcon turned (icons.h); these are the fallback.
inline constexpr uintptr_t Icon_ArrowBack = 0x138626b0;     // kArrowBackIcon
inline constexpr uintptr_t Icon_ArrowForward = 0x138627b8;  // kArrowForwardIcon
// The ⋯ row's own leading icon (Chromium's split-view icon).
inline constexpr uintptr_t Icon_SplitScene = 0x12e37490;  // kSplitSceneIcon
// static ui::ImageModel FromVectorIcon(out, const VectorIcon&, ColorVariant
// (by value, 8 bytes), int size (0 = default), const VectorIcon* badge)
inline constexpr uintptr_t ImageModel_FromVectorIcon = 0x106b272;
inline constexpr uintptr_t ImageModel_dtor = 0x106b19e;
// ui::ColorVariant::ColorVariant(this, ui::ColorId)
inline constexpr uintptr_t ColorVariant_ctor = 0x111857a;
// (model, int id, const std::u16string& label, const ui::ImageModel& icon)
inline constexpr uintptr_t SimpleMenuModel_AddItemWithIcon = 0x2ad59ae;
// views::View::View(this): a plain view (no layout manager).
inline constexpr uintptr_t View_ctor = 0x1124a0a;
// The outline of every tab, vertical ones included, in which it draws its fill,
// hover and press: SkPath EdgeTabStyleViews::GetPath(this, SkPath* out, int
// pathType, float scale, const int* isUnscaled). A vertical tab's is one rounded
// rectangle, built by the SkRRect::setRectXY call whose return address is
// EdgeTabStyleViews_GetPath_setRectXY_return, so the tab's shape is decided there.
inline constexpr uintptr_t EdgeTabStyleViews_GetPath = 0x1149240;
inline constexpr uintptr_t EdgeTabStyleViews_GetPath_setRectXY_return =
    0x1149970;
// SkPath& SkPath::arcTo(this, SkPoint radii, float rotation, ArcSize, Direction,
// SkPoint end): how GetPath rounds each corner of a horizontal tab's outline. It
// makes four arcs, in order: the left foot (a concave tail from the bottom, one
// radius out from the left side), the top-left corner, the top-right corner and
// the right foot. Their return addresses are below.
inline constexpr uintptr_t SkPath_arcTo = 0x114ad70;
inline constexpr uintptr_t EdgeTabStyleViews_GetPath_leftFoot_return =
    0x1149769;
inline constexpr uintptr_t EdgeTabStyleViews_GetPath_topLeftArc_return =
    0x11497cc;
inline constexpr uintptr_t EdgeTabStyleViews_GetPath_topRightArc_return =
    0x1149847;
inline constexpr uintptr_t EdgeTabStyleViews_GetPath_rightFoot_return =
    0x11498c1;
// A vertical tab's outline (pathTypes 0 and 1) is built by the same four arcs,
// except that its fourth, the bottom-right corner, is a call at its own return
// address: it ends one radius in from the right side, at the tab's bottom.
inline constexpr uintptr_t EdgeTabStyleViews_GetPath_bottomRightArc_return =
    0xa1e4121;
// A vertical tab's outline: GetPath builds an SkRRect (setRectXY, above) and adds
// it to the path with SkPath::addRRect(this, const SkRRect&, direction,
// startIndex), whose call returns to EdgeTabStyleViews_GetPath_addRRect_return.
inline constexpr uintptr_t EdgeTabStyleViews_GetPath_addRRect_return =
    0x1149989;
inline constexpr uintptr_t SkPath_addRRect = 0x2503850;
// SkPath& SkPath::moveTo(this, SkPoint).
inline constexpr uintptr_t SkPath_moveTo = 0x114ab00;
// SkPath& SkPath::lineTo(this, SkPoint): the call in GetPath, returning to
// EdgeTabStyleViews_GetPath_topEdge_return, draws the top edge from the top-left
// corner to where the top-right arc begins.
inline constexpr uintptr_t SkPath_lineTo = 0x1103eb0;
inline constexpr uintptr_t EdgeTabStyleViews_GetPath_topEdge_return = 0x114980d;
// The lineTo after the top-right arc draws the right side down to where the
// right foot (or a vertical tab's bottom-right arc) begins.
inline constexpr uintptr_t EdgeTabStyleViews_GetPath_rightEdge_return =
    0x114987d;
// EdgeTabStrip::UpdateDropShadow (rva 0x2a55440) shadows the horizontal strip's
// active tab, outlined by GetPath (pathType 1) through the call returning to
// EdgeTabStrip_UpdateDropShadow_activeTabPath_return. When that tab is in a
// split, it extends the outline by every other tab of TabStrip::GetTabsInSplit
// (it and one neighbour), each through the call returning to
// EdgeTabStrip_UpdateDropShadow_splitMemberPath_return; with none, it closes
// the outline.
inline constexpr uintptr_t EdgeTabStrip_UpdateDropShadow_activeTabPath_return =
    0x26cbd57;
inline constexpr uintptr_t
    EdgeTabStrip_UpdateDropShadow_splitMemberPath_return = 0xa1e742a;
// bool EdgeTabStyleViews::IsLeftSplitTab / IsRightSplitTab(Tab*): the tab is
// the first of its TabStrip::GetTabsInSplit / the last. GetPath asks after the
// top-left arc and again after the top-right one; for a first member it draws
// the top edge on to a square right side by lineTo calls of its own, skipping
// the top edge and top-right arc above, and leaves a later one without its
// left foot and top-left arc. Edge pairs a split's tabs two by two, so in a
// grown split the first member alone came out square.
inline constexpr uintptr_t EdgeTabStyleViews_IsLeftSplitTab = 0x1149b5c;
inline constexpr uintptr_t EdgeTabStyleViews_IsRightSplitTab = 0x1149ba0;
// SkPath::SkPath(this, SkPathFillType): an empty path.
inline constexpr uintptr_t SkPath_ctor = 0x1076400;
// SkRRect::setRectXY(this, const SkRect*, float rx, float ry): zeroes the rest
// of `this` itself when the rect is valid; one radius on every corner.
inline constexpr uintptr_t SkRRect_setRectXY = 0x1077660;
// The vftable (offset 0) of SplitTabView, the view that holds a split's member
// tabs side by side in one row of the vertical list and paints their shared
// rounded group fill in its OnPaint.
inline constexpr uintptr_t SplitTabView_vftable = 0x123738a8;
// The return address of SplitTabView::OnPaint's call to Canvas::DrawRoundRect
// (rva 0x9fc3b30 +0x1cf): the call that paints the group's rounded fill.
inline constexpr uintptr_t SplitTabView_OnPaint_DrawRoundRect_return =
    0x7bb83a6;
// void gfx::Canvas::DrawRoundRect(this, const gfx::Rect*, int radius,
// const cc::PaintFlags*), a rounded rectangle of one radius on every corner.
inline constexpr uintptr_t Canvas_DrawRoundRect = 0xe8202ca;
// void gfx::Canvas::DrawRect(this, const gfx::Rect*, const cc::PaintFlags*).
inline constexpr uintptr_t Canvas_DrawRect = 0x25034a4;
// SkRRect::setRectRadii(this, const SkRect*, const SkVector radii[4]): the
// radii run upper-left, upper-right, lower-right, lower-left.
inline constexpr uintptr_t SkRRect_setRectRadii = 0x2d1c40;
// (view, const std::optional<gfx::Size>*): {int width, int height, bool}.
inline constexpr uintptr_t View_SetPreferredSize = 0x292c0d4;
// (view, const gfx::Rect&)
inline constexpr uintptr_t View_SetBoundsRect = 0x10770d8;
// gfx::Rect View::GetBoundsInScreen(this) (through the hidden out pointer),
// in screen DIPs.
inline constexpr uintptr_t View_GetBoundsInScreen = 0x2587320;
// static View::ConvertPointFromScreen(const View* to, gfx::Point* in out):
// screen DIPs -> `to`'s coordinates.
inline constexpr uintptr_t View_ConvertPointFromScreen = 0x25f3a3e;
// static View::ConvertPointToScreen(const View* from, gfx::Point* in out):
// `from`'s coordinates -> screen DIPs.
inline constexpr uintptr_t View_ConvertPointToScreen = 0x2587406;
// gfx::Size View::GetPreferredSize(this, const SizeBounds&) (returned through
// the hidden out pointer); zeroed SizeBounds = unbounded.
inline constexpr uintptr_t View_GetPreferredSize = 0x1052de0;
// ProposedLayout* MenuItemView::CalculateProposedLayout(LayoutDelegate* this,
// ProposedLayout* out, const SizeBounds&): every child's bounds in the row.
// `this` is the item's LayoutDelegate base (MENUITEM_layout_delegate). Since
// 157 Edge centres the children in the row less an optional top/bottom inset.
inline constexpr uintptr_t MenuItemView_CalculateProposedLayout = 0x1036e5e0;
// MenuController* MenuController::GetActiveInstance(): the open menu's, or null.
inline constexpr uintptr_t MenuController_GetActiveInstance = 0x1036f6ba;
// MenuController::Cancel(this, ExitType, int): as MenuRunnerImpl::Cancel calls
// it, with (MENU_exit_all, 0).
inline constexpr uintptr_t MenuController_Cancel = 0x1036f6f0;
// MenuItemView::ChildPreferredSizeChanged(this, View* child): drops the
// item's cached dimensions so it is measured again.
inline constexpr uintptr_t MenuItemView_ChildPreferredSizeChanged = 0x1036dc30;
// MenuItemView* MenuItemView::GetMenuItemByID(this, int id)
inline constexpr uintptr_t MenuItemView_GetMenuItemByID = 0x1036e2a0;
inline constexpr uintptr_t SimpleMenuModel_AddSeparator = 0x24bcc2c;
// size_t GetItemCount(model)
inline constexpr uintptr_t SimpleMenuModel_GetItemCount = 0x25fdd40;
// int GetCommandIdAt(model, size_t index)
inline constexpr uintptr_t SimpleMenuModel_GetCommandIdAt = 0x30b9ab0;
// void RemoveItemAt(model, size_t index)
inline constexpr uintptr_t SimpleMenuModel_RemoveItemAt = 0x104882ca;
// void SetLabel(model, size_t index, const std::u16string& label)
inline constexpr uintptr_t SimpleMenuModel_SetLabel = 0x1048836c;
// (tsm, int index, uint32 closeTypes); HideSplitView passes 1
inline constexpr uintptr_t TabStripModel_CloseWebContentsAt = 0xfe83174;
// (tsm, int index, const TabStripUserGestureDetails*)
inline constexpr uintptr_t TabStripModel_ActivateTabAt = 0xfe82a2a;
// int TabStripModel::GetIndexOfWebContents(this, WebContents*): -1 if absent.
inline constexpr uintptr_t TabStripModel_GetIndexOfWebContents = 0x1147baa;
// int TabStripModel::MoveWebContentsAt(this, int index, int to_position,
// bool select_after_move): `to_position` is the tab's index after the move.
inline constexpr uintptr_t TabStripModel_MoveWebContentsAt = 0xfe82a9e;
// A split pane's links (docs/re/split-links.md):
// bool BrowserWebContentsDelegate::ShouldOverrideNewWindowCreation(this,
// WebContents* source, RenderFrameHost* opener, WindowOpenDisposition, bool,
// mojom::CreateNewWindowParams*): asked (via
// WebContentsImpl::EdgeShouldCreateNewWindowAsync) once a page's new window is
// allowed and before it is made; true = handled, make no window.
inline constexpr uintptr_t
    BrowserWebContentsDelegate_ShouldOverrideNewWindowCreation = 0xfb5f7f0;
// WebContents* BrowserWebContentsDelegate::AddNewContents(this, WebContents*
// source, unique_ptr<WebContents>* new_contents, const GURL& target_url,
// WindowOpenDisposition, const WindowFeatures&, bool user_gesture, bool*
// was_blocked): puts a page's new tab or window into the browser.
inline constexpr uintptr_t BrowserWebContentsDelegate_AddNewContents =
    0xfb5ee80;
// unique_ptr<NavigationThrottle> SplitWindowLinkModeNavigationThrottle::
// MaybeCreateThrottleFor(out, ...): Edge's own use of the "open left links to
// the right" toggle (the first pane's same-tab links load in the last pane).
inline constexpr uintptr_t SplitWindowLinkModeThrottle_MaybeCreate = 0x270baea;
// void SplitWindowControllerImplV2::UpdateLinkedModeState(this, bool on): after
// the toggle's bool is stored (SetLinkedModeStateForTab), tells the
// split's observers, which wire Edge's two-pane link mode (readying a target
// pane: it navigated pane 1 of three to a new tab page).
inline constexpr uintptr_t SplitWindowControllerV2_UpdateLinkedModeState =
    0xfce290e;
// NavigationController::LoadURLParams(this, const GURL&) and its dtor.
inline constexpr uintptr_t LoadURLParams_ctor = 0x2b32bde;
inline constexpr uintptr_t LoadURLParams_dtor = 0x2b329e2;
// NavigationController::LoadURLWithParams(this, WeakPtr<NavigationHandle>*
// out, const LoadURLParams&): since 156 a wrapper around the Impl's
// LoadURLWithParamsForResult, which writes a base::expected instead.
inline constexpr uintptr_t NavigationControllerImpl_LoadURLWithParams =
    0x2a16bc6;
// NavigationControllerImpl* WebContentsImpl::GetController(this).
inline constexpr uintptr_t WebContentsImpl_GetController = 0x11ba290;
// bool WebContentsImpl::HasOpener(this).
inline constexpr uintptr_t WebContentsImpl_HasOpener = 0x30ad610;
// const GURL& WebContentsImpl::GetLastCommittedURL(this) (WebContents vtable
// +0x80).
inline constexpr uintptr_t WebContentsImpl_GetLastCommittedURL = 0x11b08b0;
// base::internal::WeakReference::~WeakReference(this): a WeakPtr's first field.
inline constexpr uintptr_t WeakReference_dtor = 0x1043f70;

// A new pane's tab offer (docs/re/split-offer.md):
// WebContents* chrome::AddAndReturnTabAt(BrowserWindowInterface*, const GURL&,
// uint32 extra transition flags, int index, bool foreground,
// optional<TabGroupId>*, bool pinned, optional<int>): a new tab at `index`,
// loading the URL; returns its contents.
inline constexpr uintptr_t Chrome_AddAndReturnTabAt = 0x1021edeb;
// GURL::GURL(this, const std::string_view*) and its dtor.
inline constexpr uintptr_t GURL_ctor_string = 0x1078f42;
inline constexpr uintptr_t GURL_dtor = 0x1035144;
// chrome::kEdgeUISplitWindowStartingPageURL ("edge://split-window-starting-page"):
// the page Edge's split button shows in the new pane, offering the window's
// other tabs.
inline constexpr uintptr_t EdgeUISplitWindowStartingPageURL = 0x12e1c4c8;
// bool SplitWindowController::IsStartingPage(WebContents*, bool by_url).
inline constexpr uintptr_t SplitWindowController_IsStartingPage = 0xfce3320;
// void SplitWindowControllerImplV2::OpenTabInCurrentSplitWindow(this,
// WebContents* chosen): the starting page's pick. It puts the chosen tab in
// place of the active split's LAST member (UpdateTabInSplit), where a
// two-pane split always has its starting page.
inline constexpr uintptr_t SplitWindowControllerV2_OpenTabInCurrentSplitWindow =
    0xfce2f66;
// void SplitWindowStartingUIHandler::GetTabs(this, GetTabsCallback*): the
// page's tab list, every tab of its window but those
// SplitWindowController::IsSplitWindowWebContents(WebContents*) claims (the
// contents of Edge's older split, marked by their user data).
inline constexpr uintptr_t SplitWindowStartingUIHandler_GetTabs = 0xfcbe0c0;
inline constexpr uintptr_t SplitWindowController_IsSplitWindowWebContents =
    0x270e8f6;
// void base::internal::Invoker<lambda at split_window_controller_impl_v2.cc:1331,
// WeakPtr<WebContents>>::RunOnce(BindStateBase*): the task OnSplitTabRemoved
// posts when the removed split's last member is a starting page;
// it loads chrome::kChromeUINewTabURL there, replacing the entry.
inline constexpr uintptr_t StartingPageLeftSplitTask_RunOnce = 0xfce3270;
// void StartingPageNotifierImpl::OnTabClosing(this, WebContents*): tells every
// registered starting page that the tab is gone (Page::OnTabRemoved(tab id)).
inline constexpr uintptr_t StartingPageNotifierImpl_OnTabClosing = 0xfce4f4a;
// void SplitWindowStartingUIHandler::CloseSplitWindow(this): the starting
// page's X. Edge then closes the split's LAST member too
// (SplitWindowControllerImplV2::HideSplitView(true)).
inline constexpr uintptr_t SplitWindowStartingUIHandler_CloseSplitWindow =
    0xfcbe3d0;

// A tab drag (docs/re/tab-drag.md):
// int TabDragController::ContinueDragging(this, const gfx::Point* screen DIPs):
// every pointer move of a started drag; it reorders the SELECTED tabs, or tears
// them off into a new window ~15 DIP below the strip. 0 = the drag lives on.
inline constexpr uintptr_t TabDragController_ContinueDragging = 0xfdc79aa;
// void TabDragController::EndDrag(this, EndDragReason); frees the controller.
inline constexpr uintptr_t TabDragController_EndDrag = 0xfdc74a0;
// void EventTracker::OnEvent(this, const ui::Event&): the drag's key watcher.
// Escape cancels the drag; ANY other key press or release ends it in place.
inline constexpr uintptr_t EventTracker_OnEvent = 0xfdc8930;
// int TabDragController::Drag(this, const gfx::Point* screen DIPs): what the
// strip's OnMouseDragged reaches (TabDragContextImpl::ContinueDrag converts the
// event to screen DIPs and calls it); starts the drag past the drag threshold,
// then runs ContinueDragging.
inline constexpr uintptr_t TabDragController_Drag = 0xfdc75ec;
// bool TabDragController::SetCapture(this, TabDragContext*): hands the mouse
// capture to that strip (its widget's Widget::SetCapture(context)), as the
// attach of a tab dragged in from another window does. From then on views
// sends the strip the drags and the release.
inline constexpr uintptr_t TabDragController_SetCapture = 0xfdc74e2;
// TabStrip* BrowserView::tabstrip(this): the strip the window's tab list
// draws, vertical tabs included.
inline constexpr uintptr_t BrowserView_tabstrip = 0x2678d04;
// TabDragContext* TabStrip::GetDragContext(this).
inline constexpr uintptr_t TabStrip_GetDragContext = 0x2c1405e;
// void TabStrip::StopAnimating(this): its TabContainerImpl's
// CompleteAnimationAndLayout. TabStrip::MaybeStartDrag starts nothing while the
// strip animates (TabStrip::IsAnimatingInTabStrip), as it does right after a
// tab moved or was activated.
inline constexpr uintptr_t TabStrip_StopAnimating = 0x2bfea62;
// ui::MouseEvent::MouseEvent(this, EventType, const gfx::Point* location,
// const gfx::Point* root_location, base::TimeTicks, int flags,
// int changed_button_flags, const PointerDetails*).
inline constexpr uintptr_t MouseEvent_ctor = 0x289b5d2;
// ui::PointerDetails::PointerDetails(this): a mouse's.
inline constexpr uintptr_t PointerDetails_ctor = 0x10470e76;
// ui::Event::~Event(this): all a MouseEvent needs (Tab::OnMousePressed ends
// its own synthesized one so).
inline constexpr uintptr_t Event_dtor = 0x1105958;
// static base::TimeTicks base::TimeTicks::Now() (through the hidden out
// pointer).
inline constexpr uintptr_t TimeTicks_Now = 0x1038470;

// --- the dividers between panes (docs/re/close-pane.md) ---
// EdgeMultiContentsResizeArea(this, MultiContentsView*): the 2-pane split's
// resize handle (8x8 preferred, hover pill; vertical when taller than wide).
// MultiContentsView's ctor allocates it with off::EdgeResizeArea_size bytes.
// views::EdgeTwoDimensionalResizeArea's own mouse handlers (overriding
// views::ResizeArea's): bool (view, const ui::MouseEvent&) for press / drag,
// void (view, const ui::MouseEvent&) for release, void (view) for capture lost.
inline constexpr uintptr_t ResizeArea2D_OnMousePressed = 0x10344f40;
inline constexpr uintptr_t ResizeArea2D_OnMouseDragged = 0x10344f70;
inline constexpr uintptr_t ResizeArea2D_OnMouseReleased = 0x10344f90;
inline constexpr uintptr_t ResizeArea2D_OnMouseCaptureLost = 0x10344fc0;

// --- 2-pane-only CHECK sites that int3 when a split grows past 2 members ---
// Accessible-label builder: maps a split tab's pane index to a string id
// (0x3ec4 pane0 / 0x3ec5 pane1) and `cmp eax,1; jne <int3>` crashes at index>=2.
// `jne 0x43e23e3` (0F 85 rel32, 6 bytes); NOP it so index>=2 falls through to
// the pane-1 label instead of crashing. a11y text for pane 3+ is cosmetic.
inline constexpr uintptr_t SplitA11yLabel_paneidx_jne = 0x77871d8;
// MultiContentsView::SetActiveIndex's `cmp edx,2; jae <int3>` (0F 83 rel32, 6
// bytes). The detour replaces the function while loaded; NOPing the CHECK too
// means a click on pane 3+ after unload only mis-flags the primary pane.
inline constexpr uintptr_t SetActiveIndex_index_jae = 0xfd8c9bc;

// --- a split's tabs in the tab list (tabrows.h) ---
// The horizontal strip and the vertical list lay tabs out through
// TabStripLayoutHelper, which draws a split as one row of two tabs. With 3+
// members every member after the first pair is given the second half's rect, so
// they pile up in one slot (overlapping titles, a hover showing another pane).
// Result* TabStripLayoutHelper::CalculateIdealBounds(this, Result* out,
// std::optional<int> availableWidth): one Rect per slot, {Rect* data, size_t
// count} at the start of the result. UpdateIdealBounds stores it and
// EdgeTabStripLayoutHelper::CalculatePreferredHeight sizes the container from it.
inline constexpr uintptr_t TabStripLayoutHelper_CalculateIdealBounds =
    0x1101986;
// std::vector<gfx::Rect> EdgeTabDragContextImpl::CalculateBoundsForDraggedViews(
//     this, out vector, base::span<TabSlotView* const> views): where the tabs
// being dragged are drawn, one rect per view. It too draws a split as a pair,
// and a grown split's later members each on a row of their own (seen while
// dragging a 4-pane split's tab in the vertical list).
inline constexpr uintptr_t
    EdgeTabDragContextImpl_CalculateBoundsForDraggedViews = 0xfec2770;

}  // namespace edgeplus::edge155::rva
