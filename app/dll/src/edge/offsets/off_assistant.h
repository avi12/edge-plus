// off_assistant.h — struct field offsets: the browser assistant and its driver.
#pragma once
#include <cstdint>

namespace edgeplus::edge155::off {
// --- the browser assistant ---
// EdgeToolbarView: the base CreateDiscoverButtonIfNecessary is called on, and
// the raw_ptr to the chat button (the bare button, or the one inside the
// split-button container).
inline constexpr uintptr_t EDGETOOLBAR_discoverBase = 0x5b0;
inline constexpr uintptr_t EDGETOOLBAR_chatButton = 0x5d8;
// libc++ std::u16string: a short string keeps its length in the last byte,
// and its top bit marks the long form {data, size, capacity}.
inline constexpr uintptr_t U16STRING_short_size = 0x17;
inline constexpr uint8_t U16STRING_long_flag = 0x80;
inline constexpr uintptr_t U16STRING_long_size = 0x08;
// base::Value: a std::variant whose index byte sits after its 24 bytes of
// storage (a std::string for the string alternative, index 4).
inline constexpr uintptr_t VALUE_variant_index = 0x18;
inline constexpr uint8_t VALUE_string_index = 4;
// The isolated world our scripts run in. ExecuteJavaScriptInIsolatedWorld
// accepts 1..11 and an isolated world shares the page's DOM but not its
// globals, so a page cannot see or tamper with our script.
inline constexpr int kScriptWorldId = 11;
// The isolated world Create a remix runs its scripts in: the remix executor
// (0x73f5952, after RemixAction_BuildScript) hands its script to the main
// frame's ExecuteJavaScriptInIsolatedWorld (RenderFrameHost vtable slot 0x1d0)
// with world 4. A remix's functions and state (window.__blueprintParams, the
// Appearance template) live there, so a script that re-applies one runs there.
inline constexpr int kRemixWorldId = 4;
// FindBarView: its views::Textfield* and its FindBarMatchCountLabel* (the
// "n/m" label, a views::Label whose virtual at LABEL_set_text_slot takes a
// const std::u16string_view*).
inline constexpr uintptr_t FINDBARVIEW_textfield = 0x388;
inline constexpr uintptr_t FINDBARVIEW_match_count_label = 0x390;
inline constexpr uintptr_t FINDBARLABEL_set_text_vtable_offset = 0x3a0;
// views::Label: its text context and text style (Label::GetTextContext and
// GetTextStyle are bare reads of these), which pick its font and colour id.
inline constexpr uintptr_t LABEL_text_context = 0x380;
inline constexpr uintptr_t LABEL_text_style = 0x384;
// views::Label: its full_text_ (std::unique_ptr<gfx::RenderText>), and the
// RenderText's FontList, as Label::SetFontList and Label::EdgeUpdateFontList
// (rva 0x30f0c70) read them; and the SetFontList(const FontList&) virtual,
// which EdgeTab::EdgeTab calls on the tab's title.
inline constexpr uintptr_t LABEL_render_text = 0x390;
inline constexpr uintptr_t RENDERTEXT_font_list = 0x48;
inline constexpr uintptr_t LABEL_vtbl_SetFontList = 0x390;
// A Tab's title_ (a TabTitle, a views::Label), as Tab::Tab stores it and
// Tab::UpdateForegroundColors inks it.
inline constexpr uintptr_t TAB_title = 0x950;
// LocationBarView: its views::View base, which RefreshBackground hands
// View::GetColorProvider and View::GetNativeTheme.
inline constexpr uintptr_t LOCATIONBAR_view = 0x100;
// DomDistillerContextKeyedService: its DomDistillerService base, and that
// service's DistilledPagePrefs* (ChromeDomDistillerClient::GetDistilledPagePrefs
// does exactly this: +8, then the field at +0x20).
inline constexpr uintptr_t DOMDISTILLERKEYED_service = 0x8;
inline constexpr uintptr_t DOMDISTILLERSERVICE_distilled_page_prefs = 0x20;
// views::Label: the colour asked for by SetEnabledColor, a
// std::optional<ui::ColorVariant> (the variant's 8 bytes, then the engaged
// flag), as Label::SetEnabledColor writes it.
inline constexpr uintptr_t LABEL_requested_enabled_color = 0x3d0;
inline constexpr uintptr_t LABEL_requested_enabled_color_is_set = 0x3d8;
// Bytes to allocate for a views::Label: FindBarMatchCountLabel's own fields start
// here, so a Label fits in it.
inline constexpr size_t LABEL_allocation_size = 0x4c8;
// The TextfieldController subobject HandleKeyEvent receives as `this` sits this
// far into the FindBarView (the text field is at +0x58 of it).
inline constexpr uintptr_t FINDBARVIEW_textfield_controller = 0x330;
// FindBarView: the FindBarHost* (the bar's widget) and the raw_ptr to the
// FindOptionsControlView (null until the options were first needed).
inline constexpr uintptr_t FINDBARVIEW_host = 0x368;
inline constexpr uintptr_t FINDBARVIEW_options_view = 0x428;
// FindOptionsControlView: a std::map<int, raw_ptr<FindInPageOptionToggleView>>
// (libc++): its header node's left child, the tree's root, sits at +0x338; a
// node is {left +0, right +8, parent +0x10, color +0x18, key +0x20, value +0x28}.
inline constexpr uintptr_t FINDOPTIONS_toggle_map_root = 0x338;
inline constexpr uintptr_t MAPNODE_left = 0x00;
inline constexpr uintptr_t MAPNODE_right = 0x08;
inline constexpr uintptr_t MAPNODE_key = 0x20;
inline constexpr uintptr_t MAPNODE_value = 0x28;
// FindInPageOptionToggleView: the FindBarHost* it belongs to, its id, the width
// it was built with, its title Label* and its EdgeToggleButton*; and the
// FindBarView* that FindBarHost keeps.
inline constexpr uintptr_t FINDTOGGLE_host = 0x338;
inline constexpr uintptr_t FINDBARHOST_view = 0x210;
inline constexpr uintptr_t FINDTOGGLE_id = 0x340;
inline constexpr uintptr_t FINDTOGGLE_width = 0x344;
inline constexpr uintptr_t FINDTOGGLE_label = 0x350;
inline constexpr uintptr_t FINDTOGGLE_button = 0x358;
// The toggle ids. Edge builds the first three (each only where its feature
// is on); any other id has an empty title and no meaning to Edge's find, so the
// next two are ours.
inline constexpr int FINDTOGGLE_id_match_case = 0;
inline constexpr int FINDTOGGLE_id_whole_word = 1;
inline constexpr int FINDTOGGLE_id_diacritics = 2;
inline constexpr int FINDTOGGLE_id_regexp = 3;
inline constexpr int FINDTOGGLE_id_ask = 4;
// The RegExp flag switches (find_flags.h), shown under RegExp while it is on.
inline constexpr int FINDTOGGLE_id_flag_indices = 5;
inline constexpr int FINDTOGGLE_id_flag_ignore_case = 6;
inline constexpr int FINDTOGGLE_id_flag_multiline = 7;
inline constexpr int FINDTOGGLE_id_flag_dot_all = 8;
inline constexpr int FINDTOGGLE_id_flag_unicode = 9;
inline constexpr int FINDTOGGLE_id_flag_unicode_sets = 10;
inline constexpr int FINDTOGGLE_id_flag_sticky = 11;
// ui::KeyEvent: its type (7 = key pressed) and its key code (0x0d = Enter).
inline constexpr uintptr_t KEYEVENT_type = 0x0c;
inline constexpr int32_t KEYEVENT_type_pressed = 7;
inline constexpr uint8_t KEYEVENT_key_enter = 0x0d;
// find_in_page::FindNotificationDetails (0x28 bytes): request id, number of
// matches (-1 = unknown), the match's selection rect, the active match's
// 1-based ordinal (-1 = unknown) and whether this is the final update, then a
// ref-counted pointer (null here) that the copy constructor reads, so the whole
// 0x28 must be ours.
inline constexpr size_t FINDDETAILS_size = 0x28;
inline constexpr uintptr_t FINDDETAILS_request_id = 0x00;
inline constexpr uintptr_t FINDDETAILS_matches = 0x04;
inline constexpr uintptr_t FINDDETAILS_active_ordinal = 0x18;
inline constexpr uintptr_t FINDDETAILS_is_final = 0x1c;

// --- the driver's inlined StopCapture, after its call to Stop ---
// mov qword [rdi+48h], 0; add rdi, 0B8h; mov rcx, rdi; call rel32
// (ScopedClosureRunner::RunAndReset). Returning past it skips the copy whole,
// as 156's StopCapture hook skipped the function.
inline constexpr uint8_t INLINEDSTOP_tail[] = {
    0x48, 0xc7, 0x47, 0x48, 0x00, 0x00, 0x00, 0x00, 0x48, 0x81,
    0xc7, 0xb8, 0x00, 0x00, 0x00, 0x48, 0x89, 0xf9, 0xe8};
// 158 compiled OnCooldownEnded's copy on rsi (the driver pointer lives there):
// mov qword [rsi+48h], 0; add rsi, 0B8h; mov rcx, rsi; call rel32.
inline constexpr uint8_t INLINEDSTOP_tail_rsi[] = {
    0x48, 0xc7, 0x46, 0x48, 0x00, 0x00, 0x00, 0x00, 0x48, 0x81,
    0xc6, 0xb8, 0x00, 0x00, 0x00, 0x48, 0x89, 0xf1, 0xe8};
// The tail's length including the call's rel32 (the same for both registers).
inline constexpr uintptr_t INLINEDSTOP_tail_size = 0x17;
}  // namespace edgeplus::edge155::off
