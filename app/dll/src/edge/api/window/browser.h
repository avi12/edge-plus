// browser.h — a browser window: from its HWND to its BrowserView, Browser,
// TabStripModel, MultiContentsView and Profile; and the state a feature keeps
// per window.
#pragma once
#include <windows.h>
#include <map>
#include "edge/api/binding.h"
#include "edge/api/tabs/tab_strip.h"
#include "edge/api/page/web_contents.h"
#include "edge/offsets.h"

namespace edgeplus::edge {

// HWND -> aura::Window* -> BrowserView*, the bridge to reach a browser from a
// Win32 window handle (Chromium is Aura; GetBrowserViewForNativeWindow wants the
// aura window, not the HWND).
inline void* AuraWindowForHWND(void* hwnd) {
  using Fn = void*(__fastcall*)(void*);
  return Callable<Fn>(edge155::rva::GetContentWindowForHWND)(hwnd);
}
inline void* BrowserViewForAura(void* auraWindow) {
  using Fn = void*(__fastcall*)(void*);
  return Callable<Fn>(edge155::rva::BrowserView_ForNativeWindow)(auraWindow);
}

inline void* BrowserViewMcv(void* browserView) {
  return Field<void*>(browserView, edge155::off::BV_multi_contents_view);
}

inline void* BrowserOf(void* browserView) {
  return Field<void*>(browserView, edge155::off::BV_browser);
}
inline void* TabStripModelOf(void* browser) {
  return Field<void*>(browser, edge155::off::BROWSER_tab_strip_model);
}

inline void* BrowserViewForWindow(void* hwnd) {
  void* auraWindow = AuraWindowForHWND(hwnd);
  return auraWindow ? BrowserViewForAura(auraWindow) : nullptr;
}

inline void* TsmForWindow(void* hwnd) {
  void* browserView = BrowserViewForWindow(hwnd);
  return browserView ? TabStripModelOf(BrowserOf(browserView)) : nullptr;
}

inline void* McvForWindow(void* hwnd) {
  void* browserView = BrowserViewForWindow(hwnd);
  return browserView ? BrowserViewMcv(browserView) : nullptr;
}

// Drops the state kept for closed windows: a closed window destroyed its views.
// `states` maps each window's MultiContentsView to a State whose `window` is
// that window.
template <class State>
inline void DropClosedWindows(std::map<void*, State>& states) {
  std::erase_if(states, [](const auto& entry) {
    const auto& [mcv, state] = entry;
    const bool isOpen =
        IsWindow(state.window) != 0 && McvForWindow(state.window) == mcv;
    return !isOpen;
  });
}

// The state kept for `mcv`'s window, null when there is none.
template <class State>
inline State* StateFor(std::map<void*, State>& states, void* mcv) {
  DropClosedWindows(states);
  const auto entry = states.find(mcv);
  return entry == states.end() ? nullptr : &entry->second;
}

// The Profile (BrowserContext) behind a TabStripModel's active tab, our bridge
// to that profile's ThemeService and ExtensionRegistry.
inline void* ProfileForTabStrip(void* tsm) {
  void* tab = tsm ? ActiveTab(tsm) : nullptr;
  void* webContents = tab ? TabContents(tab) : nullptr;
  return webContents ? BrowserContextOf(webContents) : nullptr;
}

}  // namespace edgeplus::edge
