// rva_theming.h — theming: the theme service, reading mode, WebUI colour scheme, Create a remix.
#pragma once
#include <cstdint>

namespace edgeplus::edge155::rva {
// --- theming (docs/re/theming.md) ---
// The whole feature rides one Edge entry point. ThemeService applies a theme
// that is already INSTALLED in the profile; the panel installs each theme (via
// Edge's own external-extension loader), and the DLL only switches between
// installed themes when Windows flips light <-> dark.
//
// Setting a theme = find the installed theme extension, then hand it to
// DoSetTheme. void ThemeService::DoSetTheme(this, const Extension*, bool
// suppress_notification): builds a fresh BrowserThemePack and (suppress=false)
// notifies, which repaints the browser in place — Edge's own path, live, no
// restart. (RevertToExtensionTheme only re-enables an already-enabled theme
// extension, so it does not switch the active theme.)
inline constexpr uintptr_t ThemeService_DoSetTheme = 0xf503070;
// void ThemeService::OnThemeBuiltFromExtension(this, const std::string& id,
// scoped_refptr<BrowserThemePack>, bool suppress_infobar): where DoSetTheme's
// asynchronous pack build lands, and the one place every route that makes a
// theme extension active ends (Edge's loader after an install, DoSetTheme, the
// sync migration). After the swap it shows the "Installed theme ... Undo" bubble
// (ThemeInstalledInfoBarDelegate::CreateForLastActiveTab, or
// ThemeService::ShowThemeInstalledInfoBar once infobars are migrated) unless the
// 4th argument (r9) is set. docs/re/theming.md.
inline constexpr uintptr_t ThemeService_OnThemeBuiltFromExtension = 0xf503180;
// extensions::ExtensionRegistry* ExtensionRegistry::Get(BrowserContext*) and
// the Extension* lookup on either of its sets (off::REGISTRY_*_set):
// const Extension* ExtensionSet::GetByID(this, const std::string& id).
inline constexpr uintptr_t ExtensionRegistry_Get = 0x10c67dc;
inline constexpr uintptr_t ExtensionSet_GetByID = 0x115d0c2;
// A theme the panel installs through the external-extension loader arrives
// DISABLED (disable reason "external extension") until the user accepts Edge's
// "extension added" prompt, and Edge also switches a theme off when another
// becomes active; a disabled theme never paints. Before a theme is applied the
// DLL turns it on with the call the prompt's Enable button makes.
// ExtensionRegistrar* ExtensionRegistrar::Get(BrowserContext*)
inline constexpr uintptr_t ExtensionRegistrar_Get = 0x29cf36e;
// void ExtensionRegistrar::EnableExtension(this, const std::string& id): moves
// the extension from the disabled set to the enabled one. It CHECKs that the
// extension is in the disabled set, so only call it for one found there.
inline constexpr uintptr_t ExtensionRegistrar_EnableExtension = 0xf334790;
// A theme once removed from Edge's extensions page is recorded in the profile's
// "external uninstalls" and the external-extension loader never installs it
// again, however often its registry entry is read. ExtensionPrefs::Get takes the
// BrowserContext; ClearExternalExtensionUninstalled(this, const std::string& id)
// drops the record. ExternalProviderManager::Get(BrowserContext*) reaches the
// manager whose CheckForExternalUpdates(this) revisits every registered external
// extension, now past the cleared record, and installs it.
inline constexpr uintptr_t ExtensionPrefs_Get = 0x2567856;
inline constexpr uintptr_t ExtensionPrefs_ClearExternalExtensionUninstalled =
    0xf333310;
// void ExtensionPrefs::AcknowledgeExternalExtension(this, const std::string& id):
// sets the extension's "ack_external" flag, the user accepting an extension added
// from outside. Without it Edge keeps such an extension off, and EnableExtension
// does nothing.
inline constexpr uintptr_t ExtensionPrefs_AcknowledgeExternalExtension =
    0xf332334;
inline constexpr uintptr_t ExternalProviderManager_Get = 0x29d8bb4;
inline constexpr uintptr_t ExternalProviderManager_CheckForExternalUpdates =
    0x29ce4c8;
// void ThemeService::UseDefaultTheme(this): drop any extension theme. Used when
// a mode has no theme assigned.
inline constexpr uintptr_t ThemeService_UseDefaultTheme = 0x2cca150;
// void ThemeService::RemoveUnusedThemes(this): Chromium keeps only the one
// active theme extension and unloads every other theme from the profile, so the
// two themes a user assigns to light and dark modes cannot both stay installed —
// the moment one is applied the other is garbage-collected, and the next flip
// finds it gone. The detour no-ops it while theming is active (theme_detours.h),
// so both assigned themes stay installed and either mode's flip is instant.
// Takes the primary `this` (rcx), reads large member offsets (+0x728, +0x6b8).
inline constexpr uintptr_t ThemeService_RemoveUnusedThemes = 0x2fc5e40;
// ThemeService* ThemeServiceFactory::GetForProfile(Profile*): the per-profile
// ThemeService (creates it if needed). Profile is a content::BrowserContext.
inline constexpr uintptr_t ThemeServiceFactory_GetForProfile = 0x107cf60;
// content::BrowserContext* WebContentsImpl::GetBrowserContext(this): the Profile
// behind any WebContents, our bridge from a pane to its ThemeService.
inline constexpr uintptr_t WebContentsImpl_GetBrowserContext = 0x11f5c10;

// --- reading mode's page theme (docs/re/reading-mode-theme.md) ---
// DomDistillerContextKeyedService* DomDistillerServiceFactory::
// GetForBrowserContext(content::BrowserContext*): the profile's distiller
// service (its DomDistillerService base at DOMDISTILLERKEYED_service).
inline constexpr uintptr_t DomDistillerServiceFactory_GetForBrowserContext =
    0x2b70760;
// void DistilledPagePrefs::SetTheme(this, dom_distiller::Theme, std::string
// source): writes the reading_view.theme pref and posts NotifyOnChangeTheme, so
// every open reading view runs readingViewController.setPreferences({theme}).
// `source` (the viewer that asked, which is skipped) is passed by value and the
// callee frees it; an empty one notifies every viewer.
inline constexpr uintptr_t DistilledPagePrefs_SetTheme = 0x105f3fb0;

// --- WebUI pages follow the theme (docs/re/webui-color-scheme.md) ---
// Two pieces make a page light or dark, and Edge feeds neither from the theme:
// the page's prefers-color-scheme (computed per WebContents) and the colors
// the WebUI draws with (chrome://theme/colors.css, built from the contents'
// color provider, whose mode is the OS's or the Appearance setting's).
// void* EdgeComputePreferredColorScheme(out, const SiteInfo*, WebContents*, void*):
// (158 added the fourth argument, passed through untouched; its entry is a hot
// stub that jumps into the cold body.)
// the pair of answers behind one page's web preferences, called from
// ChromeContentBrowserClient::OverrideWebPreferences (and its after-navigation
// and need-update siblings); out->+0 is the preferred color scheme as blink
// stores it (0 = dark, 1 = light), out->+4 the root scrollbar scheme (1 = dark).
inline constexpr uintptr_t EdgeComputePreferredColorScheme = 0xe7846dc;
// void WebContentsImpl::OnColorProviderChanged(this): `this` is the contents'
// ColorProviderSourceObserver subobject (off::WEBCONTENTS_color_observer). It
// tells the contents' observers, which makes a WebUI page fetch its colors.css
// again, then recomputes the web preferences (prefers-color-scheme).
inline constexpr uintptr_t WebContentsImpl_OnColorProviderChanged = 0x2c8f0a0;
// void NavigationControllerImpl::Reload(this, ReloadType, bool
// check_for_repost): the controller is embedded in the WebContentsImpl at
// off::WEBCONTENTS_controller.
inline constexpr uintptr_t NavigationControllerImpl_Reload = 0xf17efc0;
// void chrome::(anonymous)::ReloadInternal(Browser*, WindowOpenDisposition, bool
// bypass_cache): the one body behind chrome::Reload and ReloadBypassingCache
// (the reload button, F5, Ctrl+R). It reloads every SELECTED tab when more are
// selected than the active tab's split needs, and a split of three or more has
// all its members selected, so one pane's reload reloaded them all
// (docs/re/pane-reload.md).
inline constexpr uintptr_t kChromeReloadInternal = 0xfdd052a;
// ColorProvider* WebContentsImpl::GetColorProvider(this): the provider the
// WebUI's colors.css is generated from (ThemeSource::SendColorsCss reads it
// through the contents' vtable). It asks the contents' color provider source,
// the browser window, which builds its key through ThemeService below on every
// call, so a detour on that key decides the mode for the one call.
inline constexpr uintptr_t WebContentsImpl_GetColorProvider = 0x11ee780;
// ColorProviderKey* ThemeService::GetColorProviderKey(this, ColorProviderKey*
// out, const ColorProviderKey& nativeKey, Profile*): fills the key the browser's
// color provider is built from and returns `out`. Its mode starts as the OS's
// and is replaced only when the Appearance setting says Light or Dark.
inline constexpr uintptr_t ThemeService_GetColorProviderKey = 0x107d042;
// bool BrowserThemePack::GetColor(this, int id, SkColor* out): a theme
// extension's color for `id`, false when the theme did not set it. Its colors
// are a table of 8-byte {int id, SkColor} entries.
inline constexpr uintptr_t BrowserThemePack_GetColor = 0xf504350;
// SkColor ui::ColorProvider::GetColor(this, ui::ColorId id): the browser-wide
// colour read every view resolves an id through. Signature:
// SkColor __fastcall(void* this, int id).
inline constexpr uintptr_t ColorProvider_GetColor = 0x10c587e;
// void EdgeTab::UpdateForegroundColors(this): recomputes a tab's title, close
// and icon colours (through EdgeTabStyleViews::CalculateTargetColors and
// TabStyle::GetTabForegroundColor) whenever its state, hover, theme or window
// focus changes, and hands them to its views.
inline constexpr uintptr_t EdgeTab_UpdateForegroundColors = 0x2760490;
// bool Tab::IsActive(this): the tab is the strip's active one. EdgeTab's Tab
// base is at +0, so an EdgeTab* passes as is.
inline constexpr uintptr_t Tab_IsActive = 0x10f1ba0;
// EdgeTabStyleViews::PaintInactiveTabBackground +0x75: the return
// address of its call to PaintTabBackground, on the stack whenever a tab other
// than the active one paints its fill (a hovered one).
inline constexpr uintptr_t
    EdgeTabStyleViews_PaintInactiveTabBackground_PaintTabBackground_return =
        0x251ac71;
// EdgeTabStyleViews::CalculateTargetColors +0xbd / +0xcf: the
// return addresses of its two EdgeGetTabBackgroundColor calls (the active and
// the inactive fill), which it blends into a tab's hover target.
inline constexpr uintptr_t
    EdgeTabStyleViews_CalculateTargetColors_active_return = 0x25ff4dd;
inline constexpr uintptr_t
    EdgeTabStyleViews_CalculateTargetColors_inactive_return = 0x25ff4ef;
// EdgeTabStyleViews::PaintTab's cold part: after a SaveLayerAlpha at the tab's
// hover (throb) value it paints the tab as active (PaintTabBackground, active =
// true); this is that call's return address.
inline constexpr uintptr_t EdgeTabStyleViews_PaintTab_hover_layer_return =
    0xa152f19;
// void EdgeTabStyleViews::PaintBackgroundStroke(this, gfx::Canvas*, SkColor):
// PaintTabBackground calls it after the fill with ColorProvider::GetColor(
// 0xb12, 0xb13 when the widget is not active; 156 ids, not re-checked). It
// returns at once unless the tab is active (tab vtable +0x28, EdgeTab::IsActive)
// and the tab's controller gives a stroke thickness (controller vtable +0x270,
// TabStrip_GetStrokeThickness); else it strokes GetPath(kBorder = 1) with that
// colour, kStroke_Style, at the thickness times the canvas scale (in its cold
// part). Every tab passes through it, vertical rows included
// (docs/re/cyberpunk-skin.md).
inline constexpr uintptr_t EdgeTabStyleViews_PaintBackgroundStroke = 0x251afc4;
// int TabStrip::GetStrokeThickness(this): BrowserView::ShouldDrawTabStrokes,
// which is false whenever the vertical tab strip shows. EdgeTabStrip's
// TabSlotController vtable keeps TabStrip's at +0x270.
inline constexpr uintptr_t TabStrip_GetStrokeThickness = 0x25003b0;
// ColorProvider* views::View::GetColorProvider(this): through the view's
// widget; null for a view in none.
inline constexpr uintptr_t View_GetColorProvider = 0x10c5840;
// void EdgeTabStyleViews::PaintTab(this, gfx::Canvas*): every tab's paint, the
// vertical list's rows included (Tab::OnPaint).
inline constexpr uintptr_t EdgeTabStyleViews_PaintTab = 0x251a850;
// gfx::Font::Font(this, const std::string& name, int pixelSize): a
// scoped_refptr<PlatformFont> (PlatformFont::CreateFromNameAndSize).
inline constexpr uintptr_t Font_ctor_name_size = 0x241fa2e;
// gfx::FontList::FontList(this, const gfx::Font&) and (this, const FontList&):
// a FontList is one scoped_refptr<FontListImpl>; both take a reference.
inline constexpr uintptr_t FontList_ctor_font = 0x2e5e548;
inline constexpr uintptr_t FontList_copy_ctor = 0x107a864;
// int gfx::FontList::GetFontSize(this): the primary font's pixel size.
inline constexpr uintptr_t FontList_GetFontSize = 0x10b499e;
// unique_ptr<views::Background>* LocationBarView::EdgeCreateRoundRectBackground(
// this, out, SkColor background, SkColor stroke, SkBlendMode (3, src-over),
// bool antialias, bool shouldBorderScale): Chromium's
// CreateRoundRectBackground. A stroke of 0 makes a solid round rect
// (Painter::CreateSolidRoundRectPainter); any other a 1px border in it
// (CreateRoundRectWith1PxBorderPainter). LocationBarView::RefreshBackground
// passes the omnibox's stroke: 0 unless the
// kOmniboxLocationBarStrokeAndHoverRefresh feature is on (then ui ids 0xbc5 ->
// 0xbc6 with the hover; 156 ids, not re-checked). Its call returns to the
// _return address; the other caller is the omnibox popup's
// TopBackgroundView::OnThemeChanged.
inline constexpr uintptr_t LocationBarView_EdgeCreateRoundRectBackground =
    0x257cc8a;
inline constexpr uintptr_t LocationBarView_RefreshBackground_background_return =
    0x257c77a;
// void* views::BubbleBorder::GetInsets(this, gfx::Insets* out) const: returns
// `out`, filled {top, left, bottom, right}. Reached through the border's
// vtable slot 2 (the menu's is a plain BubbleBorder; two
// subclasses call this one and adjust its answer). Either the explicit insets
// at +0x50 (when [+0x60] is set), or the shadow's margins less the 1px line.
// A menu's top comes out 0. See docs/re/cyberpunk-skin.md, "Menu border".
inline constexpr uintptr_t BubbleBorder_GetInsets = 0x307aee0;
// int EdgeLayoutProvider::GetCornerRadiusMetric(this, views::ShapeContextTokens,
// const gfx::Size&): the radius for what is drawn, by kind. Slot 7 of the
// provider's vtable. Kind 2 is a views::MdTextButton (its UpdateBackgroundColor,
// unless the button has radii of its own); 27 the info bars' layer
// (InfoBarView::ApplyRounderCornerIfNeeded).
inline constexpr uintptr_t EdgeLayoutProvider_GetCornerRadiusMetric = 0x10a0960;
// The return address in InfoBarContainerView::OnPaintBorder of its call to
// SkRRect::setRectXY: the thin outline around the bars, in the ui colour 3040 and
// with AppLayerStyle's radius, which the page's frame has too.
inline constexpr uintptr_t InfoBarContainerView_OnPaintBorder_setRectXY_return =
    0x898723a;
// The OS light/dark signal does NOT come through Edge. ui::NativeThemeObserver
// is a base::CheckedObserver (the observer list uses CheckedObserverAdapter), so
// a hand-rolled observer object would have to fake a weak-ptr factory. Instead
// the DLL already subclasses the browser window, so it watches that window's
// WM_SETTINGCHANGE with lParam == "ImmersiveColorSet" and reads the current mode
// straight from the OS (HKCU Themes\Personalize\AppsUseLightTheme, 0 = dark).
// No Edge theme-observer ABI is touched.

// The libc++ std::string a theme id is built in (edge::ThemeIdString) is emptied in
// place, then append(const char* s). The *string* overload reads a source
// string's own fields, not a raw pointer, so this char-pointer one is used.
inline constexpr uintptr_t BasicStringChar_append = 0x249fa9c;

// --- Create a remix's Appearance script (docs/re/remix-theme.md) ---
// The remix executor builds an editor apply with RemixAction_BuildScript
// (old-build RVAs in docs/re/remix-theme.md): `(function() { try { NAME(arg,...); } catch(e) {...} })();`. A stored
// remix applied as its page loads is built elsewhere, as UTF-16:
// `(function(){try{NAME(arg,...);return true;}catch(e){return false;}})();`. Both
// reach the page through ExecuteJavaScriptInIsolatedWorld in kRemixWorldId, where
// remix_darkmode.h rewrites them; nothing here is hooked any more.

}  // namespace edgeplus::edge155::rva
