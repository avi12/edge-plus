// off_split.h — struct field offsets: the browser, tab strip, containers, control bar, links, tab drag and the tab list.
#pragma once
#include <cstdint>

namespace edgeplus::edge155::off {
// --- BrowserView ---
// MultiContentsView* within BrowserView
inline constexpr uintptr_t BV_multi_contents_view = 0x6f0;
inline constexpr uintptr_t BV_browser = 0x610;  // Browser* within BrowserView

// --- ContentsWebView ---
// bool on ContentsWebView (pane-0 fixup)
inline constexpr uintptr_t CWV_primary_flag = 0x4a8;
// WebContents* (WebView::web_contents())
inline constexpr uintptr_t CWV_web_contents = 0x3e8;

// --- Browser / TabStripModel (docs/re/tab-wiring.md) ---
// TabStripModel* within Browser
inline constexpr uintptr_t BROWSER_tab_strip_model = 0x30;
// root TabCollection* within TabStripModel
inline constexpr uintptr_t TSM_collection = 0x10;
// active TabModel* within TabStripModel
inline constexpr uintptr_t TSM_active_tab = 0x98;
// int tab count within TabCollection
inline constexpr uintptr_t TABCOLL_count = 0x20;

// --- TabModel virtual-table slots (docs/re/split-grow-impl.md) ---
// WebContents* TabInterface::GetContents(this) (as GetCurrentMainWebContents
// calls it on a split's first member).
inline constexpr uintptr_t TABMODEL_vtbl_GetContents = 0x18;
// GetSplit(this, out optional<SplitTabId>)
inline constexpr uintptr_t TABMODEL_vtbl_GetSplit = 0x118;
inline constexpr uintptr_t TABMODEL_vtbl_IsSplit = 0x108;  // bool IsSplit(this)
// tabs::TabHandle (base::SupportsHandles' int id): what UpdateTabInSplit takes
// since 159; OpenTabInCurrentSplitWindow reads it here off both tabs.
inline constexpr uintptr_t TABMODEL_handle = 0x10;

// --- ContentsContainerView ---
inline constexpr uintptr_t CCV_contents_web_view = 0x3a8;  // ContentsWebView*

// --- EdgeContentsContainerView and its ControlButtons bar ---
// The control-buttons interface subobject: its vtable holds
// SetControlButtons(unique_ptr<ControlButtons>*) @+0x10 and
// SetControlButtonsVisible(bool) @+0x18; the bar pointer lives at iface+0x200.
inline constexpr uintptr_t ECCV_buttons_iface = 0x340;
// ControlButtons* (iface + 0x200)
inline constexpr uintptr_t ECCV_control_buttons = 0x540;
inline constexpr uintptr_t ECCV_vtbl_SetControlButtons = 0x10;
inline constexpr size_t ControlButtons_size = 0x360;
inline constexpr size_t ControlButtons_button_size = 0x630;
// sizeof(views::View): its subclasses' own fields start here (ControlButtons
// @+0x330 its BrowserView, EdgeMultiContentsResizeArea @+0x330 its press point).
inline constexpr size_t View_size = 0x330;
// The tab a style serves: a pointer to the Tab base of the EdgeTab, whose views::
// View subobject (the tab view, a VerticalTab for a row of the vertical list)
// starts EDGETAB_view_offset further on.
inline constexpr uintptr_t STYLEVIEWS_tab = 0x10;
inline constexpr uintptr_t EDGETAB_view_offset = 0x18;
// EdgeTab + 0x550: the tab's layout controller. Its virtual at LAYOUT_mode_slot
// returns the tab layout mode; EdgeTabStyleViews::UseVerticalStyle (rva
// 0x1190d70) calls the tab vertical for modes LAYOUT_vertical_first through
// LAYOUT_vertical_first + LAYOUT_vertical_count - 1.
inline constexpr uintptr_t EDGETAB_layout_controller = 0x550;
inline constexpr size_t LAYOUT_mode_slot = 7;
inline constexpr uint32_t LAYOUT_vertical_first = 2;
inline constexpr uint32_t LAYOUT_vertical_count = 3;
// sizeof(a FocusableViewsMap): a base::flat_map, i.e. a vector {data, size,
// capacity}; all zero is empty.
inline constexpr size_t FocusableViewsMap_size = 0x18;
// The ui::ColorId Edge's split ⋯ items draw their icons in.
inline constexpr int MENU_icon_color_id = 0x177;
// views::MenuController::ExitType::kAll: close the whole menu.
inline constexpr int MENU_exit_all = 1;
// views::BubbleBorder::arrow_ (an int): found by dumping borders of the popups
// that open from the toolbar, which carry 0 or 1 here, against the web-capture
// toolbar's 10 and every menu's 16. See docs/re/cyberpunk-skin.md, "Menu border".
inline constexpr uintptr_t BUBBLEBORDER_arrow = 0x10;
// Stack room for value types built only to be handed to Edge: ui::ColorVariant
// (passed on by value as its first 8 bytes), views::SizeBounds (zeroed =
// unbounded), and ui::ImageModel (an upper bound, with room to spare).
inline constexpr size_t ColorVariant_size = 16;
inline constexpr size_t SizeBounds_size = 16;
// views::SizeBounds: {width, has width, height, has height}, each a
// std::optional<int>'s value then its engaged byte, as CalculateProposedLayout
// reads it.
inline constexpr uintptr_t SIZEBOUNDS_width = 0x0;
inline constexpr uintptr_t SIZEBOUNDS_has_width = 0x4;
inline constexpr uintptr_t SIZEBOUNDS_height = 0x8;
inline constexpr uintptr_t SIZEBOUNDS_has_height = 0xc;
// sizeof(EdgeContentsContainerView), the bytes NewView allocates before
// EdgeContentsContainerView_ctor builds one.
inline constexpr size_t EdgeContentsContainerView_size = 0x558;
// A byte NewView's allocator leaves at 1 in a block it handed out poisoned.
inline constexpr uintptr_t CONTAINER_allocation_poisoned = 0x179;
inline constexpr size_t ImageModel_size_bound = 256;
// MenuItemView's icon view. GetChildPreferredSize takes a row's height from
// this view ALONE (extra children only add width), so a taller row comes from
// a taller icon view.
inline constexpr uintptr_t MENUITEM_icon_view = 0x410;
// MenuItemView's views::LayoutDelegate base, right after its views::View base.
inline constexpr size_t MENUITEM_layout_delegate = View_size;
inline constexpr size_t EdgeResizeArea_size = 0x350;
// a valid id (⋯'s); grip overrides the tooltip
inline constexpr int ControlButtons_more_string_id = 0x41e2;
// ui::MenuSeparatorType NORMAL_SEPARATOR.
inline constexpr int MENU_normal_separator = 0;
// The bar's buttons (InitButtons): ⋯ @+0x338, X @+0x348.
inline constexpr uintptr_t ControlButtons_close_button = 0x340;
// The ⋯ menu's items (SplitWindowControlMenu). BuildMenuModel adds them in
// this order: 2, 3, 5, then 0 or 1 (the switch to the other orientation), 6
// (with the link-mode feature), 4.
enum class ControlMenuCommand : int {
  kSwitchToVertical = 0,    // SetVerticalSplitStateForTab(active, true)
  kSwitchToHorizontal = 1,  // SetVerticalSplitStateForTab(active, false)
  kOpenInNewTab = 2,        // SplitAction kCopyFirstToNewTab from the first
                            // pane's ⋯, else kCopyLastToNewTab
  kSeparate = 3,            // SplitAction kDissolveKeepFirst from the first
                            // pane's ⋯, else kDissolveKeepLast
  kSendFeedback = 4,        // Edge's feedback dialog
  kSwitchSides = 5,         // SplitAction kReverseSides
  kLinkMode = 6,            // the "open left links to the right" toggle
};

// --- TabStripModel close / activate arguments ---
// TabStripModel::CloseTypes: CLOSE_USER_GESTURE, what Edge's own X passes.
inline constexpr uint32_t TSM_close_user_gesture = 1;
// sizeof(TabStripUserGestureDetails) {GestureType, base::TimeTicks}
inline constexpr size_t TSM_gesture_details_size = 16;

// --- SplitWindowController::DoActionToSplitWindow's `action` ---
// Its 6-way jump table, mapped in docs/re/collapse.md §5. Every action works on
// the split's first tab, or its last (0 and 3); the WebContents it is handed is
// only checked for null. The names are ours: Edge's own enum was not located.
enum class SplitAction : int {
  kCopyLastToNewTab = 0,   // the last tab's page, into a new background tab
  kCopyFirstToNewTab = 1,  // the first tab's page, into a new background tab
  kDissolveKeepFirst = 2,  // dissolve; the first tab comes to the front
  kDissolveKeepLast = 3,   // dissolve; the last tab comes to the front
  kCloseFirst = 4,         // CLOSES the split's first tab
  kReverseSides = 5,       // ReverseTabsInSplit: the first tab one step on
};

// --- gfx::VectorIcon path command ids in this build ---
// Decoded from kEdgeSplitWindowMoreIcon: CANVAS_DIMENSIONS 16, MOVE_TO x y,
// R_ARC_TO rx ry angle large sweep dx dy, CLOSE.
inline constexpr int ICON_NEW_PATH = 0;
inline constexpr int ICON_MOVE_TO = 7;
inline constexpr int ICON_LINE_TO = 11;    // from kArrowUpIcon
inline constexpr int ICON_R_LINE_TO = 12;  // from kArrowUpIcon
inline constexpr int ICON_V_LINE_TO = 15;  // from kArrowUpIcon
inline constexpr int ICON_R_ARC_TO = 10;
inline constexpr int ICON_CLOSE = 27;
inline constexpr int ICON_CANVAS_DIMENSIONS = 28;

// --- a split pane's links (docs/re/split-links.md) ---
// mojom::CreateNewWindowParams: opener_suppressed (bool) and target_url (GURL).
inline constexpr uintptr_t NEWWINDOW_opener_suppressed = 0x50;
inline constexpr uintptr_t NEWWINDOW_target_url = 0x80;
// WindowOpenDisposition, with Edge's own split foreground tab (12).
inline constexpr int DISPOSITION_new_foreground_tab = 3;
inline constexpr int DISPOSITION_new_background_tab = 4;
inline constexpr int DISPOSITION_split_foreground_tab = 12;
// sizeof(NavigationController::LoadURLParams) (CreateNewWindow allocates it
// with this), and of a base::WeakPtr {WeakReference, T*}.
inline constexpr size_t LoadURLParams_size = 0x478;
inline constexpr size_t WeakPtr_size = 0x10;
// SplitTabData's "open left links to the right" toggle (bool, one per split;
// a new split takes it from the edge_split_window.default_link_mode pref).
inline constexpr uintptr_t SPLITDATA_link_mode = 0x28;
// GetTabsAndIndicesInSplit's entries: {TabModel*, int strip index}.
inline constexpr size_t SPLITMEMBER_size = 0x10;
// A new pane's tab offer: sizeof(GURL), sizeof(optional<TabGroupId>), and
// SplitWindowControllerImplV2's TabStripModel*.
inline constexpr size_t GURL_size = 0x78;
inline constexpr size_t OptionalTabGroupId_size = 0x18;
inline constexpr uintptr_t SPLITCONTROLLER_tab_strip_model = 0x48;
// SplitWindowControllerImplV2's StartingPageNotifierImpl*, made by the first
// GetStartingPageNotifier (a starting page registering).
inline constexpr uintptr_t SPLITCONTROLLER_starting_page_notifier = 0x78;
// A base::BindState's first bound argument (after BindStateBase), here a
// base::WeakPtr {WeakReference::Flag*, T*}, and the flag's invalidated byte.
inline constexpr uintptr_t BINDSTATE_first_bound_argument = 0x28;
inline constexpr uintptr_t WEAKFLAG_invalidated = 4;
// SplitWindowStartingUIHandler's raw_ptr<content::WebUI>, and that WebUI's
// WebContents: the starting page's own.
inline constexpr uintptr_t STARTINGHANDLER_web_ui = 0x38;
inline constexpr uintptr_t WEBUI_web_contents = 0x68;

// --- a tab drag (docs/re/tab-drag.md) ---
// TabDragController fields: its state (TABDRAG_state_dragging_tabs once
// moving tabs), the strip it is attached to (a TabDragContext, itself a
// views::View), and vector<TabDragData> {data, size} of the dragged tabs.
inline constexpr uintptr_t TABDRAG_state = 0x38;
inline constexpr int TABDRAG_state_dragging_tabs = 1;
inline constexpr uintptr_t TABDRAG_attached_context = 0x58;
inline constexpr uintptr_t TABDRAG_drag_data = 0xe0;
inline constexpr uintptr_t TABDRAG_drag_data_count = 0xe8;
inline constexpr size_t TABDRAGDATA_size = 0x70;
inline constexpr uintptr_t TABDRAGDATA_contents = 0x10;  // WebContents*
// EndDragReason::kComplete (the pointer was released).
inline constexpr int TABDRAG_end_complete = 0;
// EndDragReason::kCancel (Escape).
inline constexpr int TABDRAG_end_cancel = 1;
// TabDragContext virtuals: Tab* GetTabForContents(this, WebContents*) and
// TabStripModel* GetTabStripModel(this). 158 added two slots around
// GetTabGroupHeader (now 0x3b8), so every slot after it moved +0x10; 157's
// 0x3b8 there CHECKed on its junk group id and crashed every tab drag.
inline constexpr uintptr_t DRAGCONTEXT_vtbl_GetTabForContents = 0x398;
inline constexpr uintptr_t DRAGCONTEXT_vtbl_GetTabStripModel = 0x3c8;
// TabDragController* GetDragController(this), null when no drag runs (it
// returns the context's +0x470), and void EndDrag(this, EndDragReason): what
// the strip's OnMouseReleased (reason complete) and OnMouseCaptureLost
// (capture lost) call.
inline constexpr uintptr_t DRAGCONTEXT_vtbl_GetDragController = 0x3d0;
inline constexpr uintptr_t DRAGCONTEXT_vtbl_EndDrag = 0x430;

// --- a press on a tab, as Tab::OnMousePressed makes it (docs/re/tab-drag.md) ---
// A tab view's TabSlotController* (its TabStrip, seen through that base).
inline constexpr uintptr_t TABVIEW_controller = 0x538;
// TabSlotController virtuals: ui::ListSelectionModel GetSelectionModel(this)
// (through the hidden out pointer) and void MaybeStartDrag(this, TabSlotView*,
// const ui::LocatedEvent&, ui::ListSelectionModel by value: the caller's copy,
// which the callee destroys). MaybeStartDrag drags the SELECTED tabs; the
// event's location is the grab point in the tab's coordinates.
inline constexpr uintptr_t SLOTCONTROLLER_vtbl_GetSelectionModel = 0x160;
inline constexpr uintptr_t SLOTCONTROLLER_vtbl_MaybeStartDrag = 0x208;
// bool IsActiveTab(this, const Tab* view): the strip's one active tab. The
// controller is the tab object's EDGETAB_layout_controller. Tab::IsActive
// (rva::Tab_IsActive) asks TabStrip::GetTabsInSplit (slot +0x230) for a split
// tab, which returns the tab and ONE neighbour of the same split (the previous,
// else the next, through GetAdjacentTab), and calls the tab active if
// either is: in a grown split a sliding pair lit up.
inline constexpr uintptr_t SLOTCONTROLLER_vtbl_IsActiveTab = 0x1f0;
// A tab object's optional<SplitTabId>: the 16-byte token @0x368, then this
// has_value byte.
inline constexpr uintptr_t TABOBJECT_has_split_id = 0x378;
inline constexpr size_t LISTSELECTIONMODEL_size = 0x38;
// ui::MouseEvent: 0x118 bytes, its gfx::PointerDetails (0x48) at its end.
inline constexpr size_t MOUSEEVENT_size = 0x118;
inline constexpr size_t POINTERDETAILS_size = 0x48;
inline constexpr int EVENT_type_mouse_pressed = 1;
// ui::EF_LEFT_MOUSE_BUTTON, in an event's flags (+0x50) and as the changed
// button.
inline constexpr int EVENT_flag_left_mouse_button = 0x800;

// --- the tab list's layout (tabrows.h) ---
// TabStripLayoutHelper's slots, {data, count}: TABSLOT_size bytes each, a type
// (TABSLOT_type_tab for a tab; the others are group headers) and the slot's
// TabSlotView*.
inline constexpr uintptr_t TABLAYOUT_slots = 0x38;
inline constexpr uintptr_t TABLAYOUT_slot_count = 0x40;
inline constexpr size_t TABSLOT_size = 0x38;
inline constexpr uintptr_t TABSLOT_type = 0x00;
inline constexpr uint32_t TABSLOT_type_tab = 0;
inline constexpr uintptr_t TABSLOT_view = 0x08;
// A tab view's split: std::optional of the split's 16-byte token, with the
// has-value flag after it.
inline constexpr uintptr_t TABVIEW_split_token = 0x350;
inline constexpr size_t TABVIEW_split_token_size = 16;
inline constexpr uintptr_t TABVIEW_split_has_value = 0x360;
// CalculateIdealBounds's result: {gfx::Rect* data, size_t count}, one Rect per
// slot.
inline constexpr uintptr_t IDEALBOUNDS_data = 0x00;
inline constexpr uintptr_t IDEALBOUNDS_count = 0x08;
// rva::EdgeTabDragContextImpl_CalculateBoundsForDraggedViews's views come as
// {data, count}; its result as {data, size, capacity} (read live: not libc++'s
// {begin, end, capacity}).
inline constexpr uintptr_t VIEWSPAN_data = 0x00;
inline constexpr uintptr_t VIEWSPAN_count = 0x08;
inline constexpr uintptr_t RECTVECTOR_data = 0x00;
inline constexpr uintptr_t RECTVECTOR_size = 0x08;

}  // namespace edgeplus::edge155::off
