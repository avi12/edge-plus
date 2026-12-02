// debugging_button.h — "Allow this session", the fourth button of Edge's "Allow
// remote debugging?" dialog. The dialog's row has room for three, so this one is
// a Win32 popup the dialog owns, placed in the gap before Allow and drawn like
// its neighbours; it never enters Edge's view tree. Mouse only: Tab does not
// reach it. UI thread only.
#pragma once
#include <windows.h>
#include "chrome/tabs/tab_shape.h"
#include "core/handles.h"
#include "theme/skin/cyberpunk_palette.h"
#include "theme/skin/skin_tone.h"
#include "theme/theme_tone.h"

namespace edgeplus::debugging_button {

inline constexpr wchar_t kWindowClass[] = L"EdgePlusAllowSession";
inline constexpr wchar_t kLabel[] = L"Allow this session";
inline constexpr wchar_t kFontFace[] = L"Segoe UI";

// DIPs, measured on the English dialog: the button's size, and how far its left
// and top edges sit from the dialog window's right and bottom edges.
inline constexpr int kWidthDip = 136;
inline constexpr int kHeightDip = 32;
inline constexpr int kFromRightDip = 296;
inline constexpr int kFromBottomDip = 76;
inline constexpr int kCornerDip = 12;
inline constexpr int kFontDip = 13;

// A click this soon after the button appears was aimed at what was there before,
// as Edge's own dialogs assume of their buttons.
inline constexpr ULONGLONG kClickGuardMilliseconds = 500;

inline constexpr uint32_t kPercent = 100;

// Edge's own dialog buttons, for when the skin is off.
inline constexpr COLORREF kDarkFill = RGB(68, 68, 68);
inline constexpr COLORREF kDarkHover = RGB(84, 84, 84);
inline constexpr COLORREF kDarkText = RGB(255, 255, 255);
inline constexpr COLORREF kLightFill = RGB(235, 235, 235);
inline constexpr COLORREF kLightHover = RGB(220, 220, 220);
inline constexpr COLORREF kLightText = RGB(26, 26, 26);

// What a click does, handed the dialog window the button belongs to.
using Click_t = void (*)(HWND dialog);
inline constinit Click_t g_onClick = nullptr;
inline constinit HWND g_hoveredButton = nullptr;

struct Colours {
  COLORREF fill;
  COLORREF border;
  COLORREF text;
};

inline COLORREF ColourRefOf(theme_tone::Argb colour) {
  const auto channel = [colour](int shift) {
    return static_cast<BYTE>((colour >> shift) & theme_tone::kChannelMask);
  };
  return RGB(channel(theme_tone::kRedShift), channel(theme_tone::kGreenShift),
             channel(theme_tone::kBlueShift));
}

// The skin's hover is a wash at the palette's own opacity (`hover`).
inline Colours ColoursFor(bool isHovered) {
  const theme_tone::Tone tone = skin_tone::Current();
  if (!tab_shape::g_isCyberpunkSkinOn) {
    const bool isLight = tone == theme_tone::Tone::kLight;
    const COLORREF idle = isLight ? kLightFill : kDarkFill;
    const COLORREF hovered = isLight ? kLightHover : kDarkHover;
    const COLORREF fill = isHovered ? hovered : idle;
    return {fill, fill, isLight ? kLightText : kDarkText};
  }
  const cyberpunk_palette::Palette& palette =
      cyberpunk_palette::PaletteFor(tone);
  const uint32_t washPercent = (palette.hover >> theme_tone::kAlphaShift) *
                               kPercent / theme_tone::kChannelMax;
  const theme_tone::Argb fill =
      isHovered ? theme_tone::Blend(palette.panel, palette.hover, washPercent)
                : palette.panel;
  return {ColourRefOf(fill), ColourRefOf(palette.off),
          ColourRefOf(palette.foreground)};
}

inline int Scaled(HWND window, int dip) {
  return MulDiv(dip, static_cast<int>(GetDpiForWindow(window)),
                USER_DEFAULT_SCREEN_DPI);
}

inline void Paint(HWND button) {
  PAINTSTRUCT paint{};
  HDC context = BeginPaint(button, &paint);
  RECT bounds{};
  GetClientRect(button, &bounds);
  const Colours colours = ColoursFor(button == g_hoveredButton);
  {
    // Declaration order: each object is deselected before it is deleted.
    const handles::UniqueBrush brush{CreateSolidBrush(colours.fill)};
    const handles::UniquePen pen{CreatePen(PS_SOLID, 1, colours.border)};
    const handles::UniqueFont font{CreateFontW(
        -Scaled(button, kFontDip), 0, 0, 0, FW_NORMAL, FALSE, FALSE, FALSE,
        DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS,
        CLEARTYPE_QUALITY, DEFAULT_PITCH, kFontFace)};
    const handles::SelectedObject brushSelection{context, brush.Get()};
    const handles::SelectedObject penSelection{context, pen.Get()};
    const handles::SelectedObject fontSelection{context, font.Get()};
    const int corner = Scaled(button, kCornerDip);
    RoundRect(context, bounds.left, bounds.top, bounds.right, bounds.bottom,
              corner, corner);
    SetBkMode(context, TRANSPARENT);
    SetTextColor(context, colours.text);
    DrawTextW(context, kLabel, -1, &bounds,
              DT_CENTER | DT_VCENTER | DT_SINGLELINE);
  }
  EndPaint(button, &paint);
}

inline void Hover(HWND button, HWND hovered) {
  g_hoveredButton = hovered;
  InvalidateRect(button, nullptr, TRUE);
}

inline void Click(HWND button) {
  const auto shownAt =
      static_cast<ULONGLONG>(GetWindowLongPtrW(button, GWLP_USERDATA));
  const bool isSettled = GetTickCount64() - shownAt >= kClickGuardMilliseconds;
  HWND dialog = GetWindow(button, GW_OWNER);
  const bool canAnswer = isSettled && g_onClick != nullptr && dialog != nullptr;
  if (canAnswer) {
    g_onClick(dialog);
  }
}

inline LRESULT CALLBACK WindowProcedure(HWND button, UINT message,
                                        WPARAM wparam, LPARAM lparam) {
  switch (message) {
    case WM_PAINT: {
      Paint(button);
      return 0;
    }
    case WM_MOUSEACTIVATE: {
      return MA_NOACTIVATE;
    }
    case WM_MOUSEMOVE: {
      const bool isNewHover = g_hoveredButton != button;
      if (isNewHover) {
        TRACKMOUSEEVENT track{sizeof(track), TME_LEAVE, button, 0};
        TrackMouseEvent(&track);
        Hover(button, button);
      }
      return 0;
    }
    case WM_MOUSELEAVE: {
      Hover(button, nullptr);
      return 0;
    }
    case WM_LBUTTONUP: {
      // Answering closes the dialog and destroys this window: nothing here may
      // touch it afterwards.
      Click(button);
      return 0;
    }
    default: {
      return DefWindowProcW(button, message, wparam, lparam);
    }
  }
}

inline HINSTANCE ThisModule() {
  HMODULE thisModule = nullptr;
  GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                         GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                     reinterpret_cast<LPCWSTR>(&WindowProcedure), &thisModule);
  return thisModule;
}

// Puts `button` where the dialog is now, shown only while the dialog is.
inline void Follow(HWND button, HWND dialog) {
  RECT bounds{};
  GetWindowRect(dialog, &bounds);
  const UINT visibility =
      IsWindowVisible(dialog) ? SWP_SHOWWINDOW : SWP_HIDEWINDOW;
  SetWindowPos(button, nullptr, bounds.right - Scaled(dialog, kFromRightDip),
               bounds.bottom - Scaled(dialog, kFromBottomDip),
               Scaled(dialog, kWidthDip), Scaled(dialog, kHeightDip),
               SWP_NOACTIVATE | SWP_NOZORDER | visibility);
}

[[nodiscard]] inline HWND Create(HWND dialog, Click_t onClick) {
  g_onClick = onClick;
  WNDCLASSEXW windowClass{sizeof(windowClass)};
  windowClass.lpfnWndProc = WindowProcedure;
  windowClass.hInstance = ThisModule();
  windowClass.hCursor = LoadCursorW(nullptr, IDC_ARROW);
  windowClass.lpszClassName = kWindowClass;
  RegisterClassExW(&windowClass);  // fails harmlessly if already registered
  const int width = Scaled(dialog, kWidthDip);
  const int height = Scaled(dialog, kHeightDip);
  HWND button = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                                kWindowClass, kLabel, WS_POPUP, 0, 0, width,
                                height, dialog, nullptr, ThisModule(), nullptr);
  if (!button) {
    return nullptr;
  }
  SetWindowLongPtrW(button, GWLP_USERDATA,
                    static_cast<LONG_PTR>(GetTickCount64()));
  const int corner = Scaled(dialog, kCornerDip);
  // The window owns the region from here.
  SetWindowRgn(button,
               CreateRoundRectRgn(0, 0, width + 1, height + 1, corner, corner),
               FALSE);
  Follow(button, dialog);
  return button;
}

// Before unload: the class would keep pointing into the freed DLL.
inline void Unregister() {
  g_onClick = nullptr;
  UnregisterClassW(kWindowClass, ThisModule());
}

}  // namespace edgeplus::debugging_button
