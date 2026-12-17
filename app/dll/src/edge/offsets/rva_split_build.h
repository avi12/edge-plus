// rva_split_build.h — the split view: panes, tab wiring, growing the data model, the ⋯ menu and hover bar, the grip.
#pragma once
#include <cstdint>

namespace edgeplus::edge155::rva {
// --- function RVAs (add to the msedge.dll base at runtime) ---
// cap: index < 2
inline constexpr uintptr_t MultiContentsView_SetWebContentsAtIndex = 0xfd8c912;
// the `2` in cmp index,2
inline constexpr uintptr_t SetWebContentsAtIndex_guard_imm = 0xfd8c91c;
// CHECK(index < 2)
inline constexpr uintptr_t MultiContentsView_SetActiveIndex = 0xfd8c9b2;
// void CloseSplitView(this): the view leaves split mode (BrowserView::
// MaybeUpdateSplitView, once the active tab is in no split). Returns at once
// unless the resize area (+0x3e8) is visible; else swaps the active pane's
// page into pane 0, empties pane 1 (ContentsWebView::SetWebContents(null)) and
// hides it and the resize area. Panes 2+ it never touches.
inline constexpr uintptr_t MultiContentsView_CloseSplitView = 0xfd8c960;
// loops the vector
inline constexpr uintptr_t MultiContentsView_UpdateContentsBorderAndOverlay =
    0x2cf7c0a;
// 2 entries + 1 sep
inline constexpr uintptr_t MultiContentsView_CalculateProposedLayout =
    0x28948b0;
// FocusableViewsMap* GetFocusableViewsMapFor(this, ContentsContainerView*):
// a lookup in MCV+0x4c0, a flat_map with an entry per container Edge itself
// built (two), so null for ours. Its one caller,
// BrowserView::MaybeUpdateStoredFocusForWebContents (every tab switch),
// dereferences it.
inline constexpr uintptr_t MultiContentsView_GetFocusableViewsMapFor =
    0x2815a2c;
inline constexpr uintptr_t EdgeMultiContentsResizeArea_ctor = 0x2c0e2f0;
inline constexpr uintptr_t EdgeContentsContainerView_ctor = 0x2c0e944;
// The one append primitive the geometry uses. EmplaceBack grows the real
// absl::InlinedVector<ChildLayout, 8> (onto the heap past 8 entries) with the
// real allocator, so calling it is the only safe way to add pane/separator
// entries from the injected DLL.
// absl::inlined_vector_internal::Storage<ChildLayout, 8>::EmplaceBack<View*,
// bool, const gfx::Rect&>
//   (rcx = &vector, rdx = View**, r8 = bool*, r9 = gfx::Rect*)
inline constexpr uintptr_t ChildLayouts_emplace_back = 0x2894d34;

// --- pane construction (ctor.md) — all must run on the UI thread ---
// (size)->void*  View allocator
inline constexpr uintptr_t CheckedOperatorNew3 = 0x1122020;
// (parent, child, index)
inline constexpr uintptr_t AddChildViewAtImpl = 0x111d81c;
// (this, bool)  vtable+0x98
inline constexpr uintptr_t View_SetVisible = 0x10ecce0;
inline constexpr uintptr_t View_GetVisible = 0x1032bd8;  // bool (this)
// vector<raw_ptr<ContentsContainerView,1>>::emplace_back<raw_ptr<...>>
// (&vec@+0x360, raw_ptr*): it MOVES the raw_ptr in, taking no BackupRefPtr
// reference, so the entry must hold one already (edge::AcquireRawPointerReference);
// the vector's destructor gives one back. A plain pointer passed as the
// raw_ptr left the count one short: closing the window freed our pane while
// its cached ChildLayout still pointed at it, and ReleaseInternal CHECKed
// (seen: a window with a grown split closed or torn off crashed Edge).
inline constexpr uintptr_t Containers_emplace_back = 0x2c0d578;
// MultiContentsView::~MultiContentsView(this), the complete destructor (the
// deleting one, 0x3314560, calls it): the window closing, a torn-off tab's
// window included.
inline constexpr uintptr_t MultiContentsView_dtor = 0x2f40758;
// base::internal::RawPtrBackupRefImpl<0>::AcquireInternal(uintptr_t), and the
// test raw_ptr's constructor makes before calling it: the address masked by
// BRP_pool_mask equals the BRP pool's base, a uint64 global at
// BRP_pool_base_global (read at the call in ChildLayouts_emplace_back).
inline constexpr uintptr_t RawPtrBackupRef_AcquireInternal = 0x1038ba0;
inline constexpr uintptr_t BRP_pool_base_global = 0x1571bc08;
inline constexpr uint64_t BRP_pool_mask = 0xfffffffc00000000;
// (this) mark layout dirty
inline constexpr uintptr_t View_InvalidateLayout = 0x1055f80;
// (view): queue a repaint of the whole view.
inline constexpr uintptr_t View_SchedulePaint = 0x1068a20;
// (this) relayout now
inline constexpr uintptr_t View_LayoutImmediately = 0x107e20e;

// --- tab wiring (docs/re/tab-wiring.md): give a grown pane real web content ---
// (cwv, WebContents*)
inline constexpr uintptr_t ContentsWebView_SetWebContents = 0x2814ce0;
// (WebContents*) force-paint a bg tab
inline constexpr uintptr_t WebContents_WasShown = 0x2878af0;
// (tsm, int index) bounds-checked
inline constexpr uintptr_t TabStripModel_GetWebContentsAt = 0x10f3c1e;

// --- the feed pipeline (controller.md) ---
// void BrowserView::MaybeUpdateSplitView(this, WebContents* forContents): with
// the contents no longer in a split, runs MultiContentsView::CloseSplitView
// (clears pane 1, hides the resize area, moves content to container 0). The
// relayout a tab leaving a split would trigger, so a window is full-width right
// after a split is dissolved rather than on the user's next interaction.
inline constexpr uintptr_t BrowserView_MaybeUpdateSplitView = 0x2ad0420;

// --- native split data-model grow (docs/re/split-insert.md, split-grow-impl.md) ---
// (size)->void*  (non-View new)
inline constexpr uintptr_t EdgeOperatorNew = 0x32ad330;
// operator delete(void*): jumps to Edge's free (the allocator shim).
inline constexpr uintptr_t EdgeOperatorDelete = 0x32ad390;
// split_tabs::LogSplitView{Created,Updated}UKM(TabStripModel*, const
// SplitTabId&): split metrics, each CHECK(ListTabs().size() == 2). Created runs
// from AddToSplitImpl, Updated from UpdateTabInSplitImpl and when a split
// member's page becomes primary (it navigates).
inline constexpr uintptr_t SplitTabs_LogSplitViewCreatedUKM = 0xfe6b136;
inline constexpr uintptr_t SplitTabs_LogSplitViewUpdatedUKM = 0xfe6b196;
// (out base::Token*) random 16B id
inline constexpr uintptr_t TokenCreateRandom = 0x1d84ae0;
// create 2-pane (caps at 2)
inline constexpr uintptr_t TabStripModel_AddToNewSplit = 0xfe83bda;
// N-generic add worker
inline constexpr uintptr_t TabStripModel_AddToSplitImpl = 0xfe83c32;
// void UpdateTabInSplit(tsm, TabHandle splitMember, TabHandle newTab, int
// type): since 159 both tabs go by handle (TABMODEL_handle), each resolved
// through the handle map and CHECKed to belong to `tsm`; 158 took the member's
// TabModel* and the new tab's strip index. Type 0 puts newTab in the member's
// place.
inline constexpr uintptr_t TabStripModel_UpdateTabInSplit = 0xfe83a84;
inline constexpr uintptr_t TabStripModel_RemoveSplitImpl = 0xfe82dae;
inline constexpr uintptr_t GetTabsAndIndicesInSplit = 0xfe82328;
// (tsm, &id)->SplitTabData*
inline constexpr uintptr_t GetSplitData = 0xfe824a8;
// (rootColl, int)->TabModel*
inline constexpr uintptr_t GetTabAtIndexRecursive = 0x1056e82;
// (rootColl, TabModel*)->int
inline constexpr uintptr_t GetIndexOfTabRecursive = 0x1055e48;
// (aura::Window*)->BrowserView*
inline constexpr uintptr_t BrowserView_ForNativeWindow = 0x110fd18;
// (HWND)->aura::Window*
inline constexpr uintptr_t GetContentWindowForHWND = 0x23f7426;

// --- the split's 3-dot menu (extension point for directional "add pane") ---
inline constexpr uintptr_t SplitTabMenuModel_ctor = 0xfe80e70;
inline constexpr uintptr_t SplitTabMenuModel_ExecuteCommand = 0xfe81040;
// (model, cmd_id, &u16string)
inline constexpr uintptr_t SimpleMenuModel_AddItem = 0x1122252;
// diag: the ⋯ split menu
inline constexpr uintptr_t WebUISplitTabsControl_HandleContextMenu = 0xfc76618;

// --- collapse (docs/re/collapse.md): split button while split = keep active ---
// SplitWindowControllerImplV2::DoActionToSplitWindow(controller, WebContents*,
// int action), `action` one of off::SplitAction.
inline constexpr uintptr_t SplitWindowController_DoAction = 0xfce2c90;

// --- per-pane hover controls (the X / ⋯ bar, old-toolbar mode) ---
// EnsureControlButtons builds a ControlButtons bar for containers 0 and 1 only,
// and ShowSplitView registers hover on the FIRST and LAST member's WebContents
// only, so a middle pane has a bar but no hover and pane 3+ has hover but no bar.
// (this, BrowserView*, bool not_first)
inline constexpr uintptr_t ControlButtons_ctor = 0xfcde210;
// ControlButtons::Button(this, const gfx::VectorIcon&): one round icon button
// of the bar (AddButton allocates it with ControlButtons_button_size bytes).
inline constexpr uintptr_t ControlButtons_Button_ctor = 0xfcde49e;
// Static: (WebContents* a, WebContents* b) -> CreateOrGet + StartObserving each
// (idempotent; a no-op under the new toolbar).
inline constexpr uintptr_t SplitWindow_ListenWebContentsInputEvent = 0xfce28a2;
// What a pane's hover runs: show the bar of the container showing the given
// WebContents, hide the rest. (controller, WebContents*) -> bool. Controller
// from the Browser.
inline constexpr uintptr_t SplitWindowController_ShowControlButton = 0xfce2c00;
// (Browser*)
inline constexpr uintptr_t SplitWindowController_FromBrowser = 0x2b9f07a;

// --- the drag grip in the hover bar (docs/re/drag-dock.md) ---
// AddButton(bar, int tooltip_string_id, const gfx::VectorIcon*, bool clickable)
// -> ControlButtons::Button*; clickable=false wires no click handler.
inline constexpr uintptr_t ControlButtons_AddButton = 0xfcde9e2;
// InitLayout(bar): BoxLayout + preferred size {32 * visible children, 32}.
inline constexpr uintptr_t ControlButtons_InitLayout = 0xfcde2e4;
// (parent, child, size_t index)
inline constexpr uintptr_t View_ReorderChildView = 0x24b275c;
// (parent, child) non-deleting
inline constexpr uintptr_t View_RemoveChildView = 0x24b4f2e;
// static (src, dst, gfx::Point*) in place
inline constexpr uintptr_t View_ConvertPointToTarget = 0x1074246;
// (view, const std::u16string&)
inline constexpr uintptr_t View_SetTooltipText = 0x1164474;
// views::Button's mouse handlers (vtable +0x118..+0x130 of every button,
// ControlButtons::Button included). A real press on a pane bar never reaches
// the window procedure as WM_LBUTTONDOWN, so the grip is driven from here.
// bool (button, const ui::MouseEvent&)
inline constexpr uintptr_t Button_OnMousePressed = 0x1037d740;
// bool (button, const ui::MouseEvent&)
inline constexpr uintptr_t Button_OnMouseDragged = 0x1037d760;
// void (button, const ui::MouseEvent&)
inline constexpr uintptr_t Button_OnMouseReleased = 0x1037d790;
// void (button)
inline constexpr uintptr_t Button_OnMouseCaptureLost = 0x1037d7b0;
// int ui::MouseEvent::GetClickCount(this): 2 on the second click of a double
// click (EdgeTwoDimensionalResizeArea resets its panes on that release).
inline constexpr uintptr_t MouseEvent_GetClickCount = 0x104779b0;
// bool views::View::IsMouseHovered(this): the cursor is over the view now.
inline constexpr uintptr_t View_IsMouseHovered = 0x25f38c4;

}  // namespace edgeplus::edge155::rva
