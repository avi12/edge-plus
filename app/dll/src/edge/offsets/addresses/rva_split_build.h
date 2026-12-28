// rva_split_build.h — the split view: panes, tab wiring, growing the data model, the ⋯ menu and hover bar, the grip.
#pragma once
#include <cstdint>

namespace edgeplus::edge155::rva {
// --- function RVAs (add to the msedge.dll base at runtime) ---
// cap: index < 2
inline constexpr uintptr_t MultiContentsView_SetWebContentsAtIndex = 0xfd00f32;
// the `2` in cmp index,2
inline constexpr uintptr_t SetWebContentsAtIndex_guard_imm = 0xfd00f3c;
// CHECK(index < 2)
inline constexpr uintptr_t MultiContentsView_SetActiveIndex = 0xfd00fd2;
// void CloseSplitView(this): the view leaves split mode (BrowserView::
// MaybeUpdateSplitView, once the active tab is in no split). Returns at once
// unless the resize area (+0x3e8) is visible; else swaps the active pane's
// page into pane 0, empties pane 1 (ContentsWebView::SetWebContents(null)) and
// hides it and the resize area. Panes 2+ it never touches.
inline constexpr uintptr_t MultiContentsView_CloseSplitView = 0xfd00f80;
// loops the vector
inline constexpr uintptr_t MultiContentsView_UpdateContentsBorderAndOverlay =
    0x2cfa75a;
// 2 entries + 1 sep
inline constexpr uintptr_t MultiContentsView_CalculateProposedLayout =
    0x2a12680;
// FocusableViewsMap* GetFocusableViewsMapFor(this, ContentsContainerView*):
// a lookup in MCV+0x4c0, a flat_map with an entry per container Edge itself
// built (two), so null for ours. Its one caller,
// BrowserView::MaybeUpdateStoredFocusForWebContents (every tab switch),
// dereferences it.
inline constexpr uintptr_t MultiContentsView_GetFocusableViewsMapFor =
    0x2f7dd3e;
inline constexpr uintptr_t EdgeMultiContentsResizeArea_ctor = 0x295fe40;
inline constexpr uintptr_t EdgeContentsContainerView_ctor = 0x2960494;
// The one append primitive the geometry uses. EmplaceBack grows the real
// absl::InlinedVector<ChildLayout, 8> (onto the heap past 8 entries) with the
// real allocator, so calling it is the only safe way to add pane/separator
// entries from the injected DLL.
// absl::inlined_vector_internal::Storage<ChildLayout, 8>::EmplaceBack<View*,
// bool, const gfx::Rect&>
//   (rcx = &vector, rdx = View**, r8 = bool*, r9 = gfx::Rect*)
inline constexpr uintptr_t ChildLayouts_emplace_back = 0x25c2150;

// --- pane construction (ctor.md) — all must run on the UI thread ---
// (size)->void*  View allocator
inline constexpr uintptr_t CheckedOperatorNew3 = 0x11625e0;
// (parent, child, index)
inline constexpr uintptr_t AddChildViewAtImpl = 0x115dbe4;
// (this, bool)  vtable+0x98
inline constexpr uintptr_t View_SetVisible = 0x112bfe0;
inline constexpr uintptr_t View_GetVisible = 0x1074128;  // bool (this)
// vector<raw_ptr<ContentsContainerView,1>>::emplace_back<raw_ptr<...>>
// (&vec@+0x360, raw_ptr*): it MOVES the raw_ptr in, taking no BackupRefPtr
// reference, so the entry must hold one already (edge::AcquireRawPointerReference);
// the vector's destructor gives one back. A plain pointer passed as the
// raw_ptr left the count one short: closing the window freed our pane while
// its cached ChildLayout still pointed at it, and ReleaseInternal CHECKed
// (seen: a window with a grown split closed or torn off crashed Edge).
inline constexpr uintptr_t Containers_emplace_back = 0x295f0c8;
// MultiContentsView::~MultiContentsView(this), the complete destructor (the
// deleting one calls it): the window closing, a torn-off tab's
// window included.
inline constexpr uintptr_t MultiContentsView_dtor = 0x2f50f78;
// base::internal::RawPtrBackupRefImpl<0>::AcquireInternal(uintptr_t), and the
// test raw_ptr's constructor makes before calling it: the address masked by
// BRP_pool_mask equals the BRP pool's base, a uint64 global at
// BRP_pool_base_global (read at the call in ChildLayouts_emplace_back).
inline constexpr uintptr_t RawPtrBackupRef_AcquireInternal = 0x107a460;
inline constexpr uintptr_t BRP_pool_base_global = 0x156c7c08;
inline constexpr uint64_t BRP_pool_mask = 0xfffffffc00000000;
// (this) mark layout dirty
inline constexpr uintptr_t View_InvalidateLayout = 0x1098650;
// (view): queue a repaint of the whole view.
inline constexpr uintptr_t View_SchedulePaint = 0x10b0020;
// (this) relayout now
inline constexpr uintptr_t View_LayoutImmediately = 0x10c44ae;

// --- tab wiring (docs/re/tab-wiring.md): give a grown pane real web content ---
// (cwv, WebContents*)
inline constexpr uintptr_t ContentsWebView_SetWebContents = 0x2e1c680;
// (WebContents*) force-paint a bg tab
inline constexpr uintptr_t WebContents_WasShown = 0x289bfc0;
// (tsm, int index) bounds-checked
inline constexpr uintptr_t TabStripModel_GetWebContentsAt = 0x1133fae;

// --- the feed pipeline (controller.md) ---
// void BrowserView::MaybeUpdateSplitView(this, WebContents* forContents): with
// the contents no longer in a split, runs MultiContentsView::CloseSplitView
// (clears pane 1, hides the resize area, moves content to container 0). The
// relayout a tab leaving a split would trigger, so a window is full-width right
// after a split is dissolved rather than on the user's next interaction.
inline constexpr uintptr_t BrowserView_MaybeUpdateSplitView = 0x2a87202;

// --- native split data-model grow (docs/re/split-insert.md, split-grow-impl.md) ---
// (size)->void*  (non-View new)
inline constexpr uintptr_t EdgeOperatorNew = 0x32ca100;
// operator delete(void*): jumps to Edge's free (the allocator shim).
inline constexpr uintptr_t EdgeOperatorDelete = 0x32ca160;
// split_tabs::LogSplitView{Created,Updated}UKM(TabStripModel*, const
// SplitTabId&): split metrics, each CHECK(ListTabs().size() == 2). Created runs
// from AddToSplitImpl, Updated from UpdateTabInSplitImpl and when a split
// member's page becomes primary (it navigates).
inline constexpr uintptr_t SplitTabs_LogSplitViewCreatedUKM = 0xfde0576;
inline constexpr uintptr_t SplitTabs_LogSplitViewUpdatedUKM = 0xfde05d6;
// (out base::Token*) random 16B id
inline constexpr uintptr_t TokenCreateRandom = 0x1dc0270;
// create 2-pane (caps at 2)
inline constexpr uintptr_t TabStripModel_AddToNewSplit = 0xfdf909a;
// N-generic add worker
inline constexpr uintptr_t TabStripModel_AddToSplitImpl = 0xfdf90f2;
// void UpdateTabInSplit(tsm, TabHandle splitMember, TabHandle newTab, int
// type): since 159 both tabs go by handle (TABMODEL_handle), each resolved
// through the handle map and CHECKed to belong to `tsm`; 158 took the member's
// TabModel* and the new tab's strip index. Type 0 puts newTab in the member's
// place.
inline constexpr uintptr_t TabStripModel_UpdateTabInSplit = 0xfdf8f44;
inline constexpr uintptr_t TabStripModel_RemoveSplitImpl = 0xfdf826e;
inline constexpr uintptr_t GetTabsAndIndicesInSplit = 0xfdf77e8;
// (tsm, &id)->SplitTabData*
inline constexpr uintptr_t GetSplitData = 0xfdf7968;
// (rootColl, int)->TabModel*
inline constexpr uintptr_t GetTabAtIndexRecursive = 0x1098a82;
// (rootColl, TabModel*)->int
inline constexpr uintptr_t GetIndexOfTabRecursive = 0x10984b8;
// (aura::Window*)->BrowserView*
inline constexpr uintptr_t BrowserView_ForNativeWindow = 0x1155e88;
// (HWND)->aura::Window*
inline constexpr uintptr_t GetContentWindowForHWND = 0x245b9e6;

// --- the split's 3-dot menu (extension point for directional "add pane") ---
inline constexpr uintptr_t SplitTabMenuModel_ctor = 0xfdf6330;
inline constexpr uintptr_t SplitTabMenuModel_ExecuteCommand = 0xfdf6500;
// (model, cmd_id, &u16string)
inline constexpr uintptr_t SimpleMenuModel_AddItem = 0x1162812;
// diag: the ⋯ split menu
inline constexpr uintptr_t WebUISplitTabsControl_HandleContextMenu = 0xfbe8fe8;

// --- collapse (docs/re/collapse.md): split button while split = keep active ---
// SplitWindowControllerImplV2::DoActionToSplitWindow(controller, WebContents*,
// int action), `action` one of off::SplitAction.
inline constexpr uintptr_t SplitWindowController_DoAction = 0xfc56400;

// --- per-pane hover controls (the X / ⋯ bar, old-toolbar mode) ---
// EnsureControlButtons builds a ControlButtons bar for containers 0 and 1 only,
// and ShowSplitView registers hover on the FIRST and LAST member's WebContents
// only, so a middle pane has a bar but no hover and pane 3+ has hover but no bar.
// (this, BrowserView*, bool not_first)
inline constexpr uintptr_t ControlButtons_ctor = 0xfc51990;
// ControlButtons::Button(this, const gfx::VectorIcon&): one round icon button
// of the bar (AddButton allocates it with ControlButtons_button_size bytes).
inline constexpr uintptr_t ControlButtons_Button_ctor = 0xfc51c1e;
// Static: (WebContents* a, WebContents* b) -> CreateOrGet + StartObserving each
// (idempotent; a no-op under the new toolbar).
inline constexpr uintptr_t SplitWindow_ListenWebContentsInputEvent = 0xfc56012;
// What a pane's hover runs: show the bar of the container showing the given
// WebContents, hide the rest. (controller, WebContents*) -> bool. Controller
// from the Browser.
inline constexpr uintptr_t SplitWindowController_ShowControlButton = 0xfc56370;
// (Browser*)
inline constexpr uintptr_t SplitWindowController_FromBrowser = 0x2bdb73a;

// --- the drag grip in the hover bar (docs/re/drag-dock.md) ---
// AddButton(bar, int tooltip_string_id, const gfx::VectorIcon*, bool clickable)
// -> ControlButtons::Button*; clickable=false wires no click handler.
inline constexpr uintptr_t ControlButtons_AddButton = 0xfc52162;
// InitLayout(bar): BoxLayout + preferred size {32 * visible children, 32}.
inline constexpr uintptr_t ControlButtons_InitLayout = 0xfc51a64;
// (parent, child, size_t index)
inline constexpr uintptr_t View_ReorderChildView = 0x24d780c;
// (parent, child) non-deleting
inline constexpr uintptr_t View_RemoveChildView = 0x24d9fde;
// static (src, dst, gfx::Point*) in place
inline constexpr uintptr_t View_ConvertPointToTarget = 0x10b5ee6;
// (view, const std::u16string&)
inline constexpr uintptr_t View_SetTooltipText = 0x11a3c24;
// views::Button's mouse handlers (vtable +0x118..+0x130 of every button,
// ControlButtons::Button included). A real press on a pane bar never reaches
// the window procedure as WM_LBUTTONDOWN, so the grip is driven from here.
// bool (button, const ui::MouseEvent&)
inline constexpr uintptr_t Button_OnMousePressed = 0x102f00f0;
// bool (button, const ui::MouseEvent&)
inline constexpr uintptr_t Button_OnMouseDragged = 0x102f0110;
// void (button, const ui::MouseEvent&)
inline constexpr uintptr_t Button_OnMouseReleased = 0x102f0140;
// void (button)
inline constexpr uintptr_t Button_OnMouseCaptureLost = 0x102f0160;
// int ui::MouseEvent::GetClickCount(this): 2 on the second click of a double
// click (EdgeTwoDimensionalResizeArea resets its panes on that release).
inline constexpr uintptr_t MouseEvent_GetClickCount = 0x103ea330;
// bool views::View::IsMouseHovered(this): the cursor is over the view now.
inline constexpr uintptr_t View_IsMouseHovered = 0x25c1144;

}  // namespace edgeplus::edge155::rva
