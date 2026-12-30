// colour_roles.h — which of Edge's colours the Cyberpunk skin takes over and the
// kit role (theme/skin/cyberpunk_palette.h) each one plays. Edge names every
// colour id (Chromium's `kColor...` enumerators, plus its own `kColorEdge...`)
// in a table inside msedge.dll, so the ids are looked up by these names at run
// time (colour_ids.h) and the skin follows an Edge update without a new number.
// Names are grouped by role, in the kit's order. Pure.
//
// What is left out on purpose: the tab strip's own ids (the tab skin owns
// them, colour_detours.h), the frame, the toolbar's and the omnibox's fills
// (the theme's and Edge's own; the skin only frames them), and every
// `kColorWeb...` id, which web pages' form controls and scrollbars draw with:
// a page keeps its own look.
#pragma once
#include <string_view>
#include "theme/skin/cyberpunk_palette.h"

namespace edgeplus::colour_roles {

using cyberpunk_palette::Role;

struct Entry {
  std::string_view name;
  Role role;
};

inline constexpr Entry kEntries[] = {
    // --- Surfaces that float or take text: the kit's panel ------------------
    {"kColorMenuBackground", Role::kPanel},
    {"kColorEdgeMenuBackgroundTransparent", Role::kPanel},
    {"kColorEdgeMenuBackgroundSemiTransparent", Role::kPanel},
    {"kColorEdgeMenuHeaderBackground", Role::kPanel},
    {"kColorDropdownBackground", Role::kPanel},
    {"kColorDialogBackground", Role::kPanel},
    {"kColorEdgeBackgroundDialog", Role::kPanel},
    {"kColorBubbleBackground", Role::kPanel},
    {"kColorBubbleFooterBackground", Role::kPanel},
    {"kColorTextfieldBackground", Role::kPanel},
    {"kColorComboboxBackground", Role::kPanel},
    {"kColorTableBackground", Role::kPanel},
    {"kColorTreeBackground", Role::kPanel},
    {"kColorFindBarBackground", Role::kPanel},
    {"kColorStatusBubbleBackgroundFrameActive", Role::kPanel},
    {"kColorStatusBubbleBackgroundFrameInactive", Role::kPanel},
    {"kColorToastBackground", Role::kPanel},
    // The infobar ("Installed theme ... Undo"): its buttons take the skin's "on"
    // colour, which reads only on the skin's own panel, not Edge's light bar.
    {"kColorInfoBarBackground", Role::kPanel},
    {"kColorButtonBackground", Role::kPanel},
    {"kColorLocationBarBackground", Role::kField},
    {"kColorLocationBarBackgroundHovered", Role::kField},
    {"kColorToolbarSearchFieldBackground", Role::kPanel},
    {"kColorToolbarSearchFieldBackgroundHover", Role::kPanel},
    {"kColorToolbarSearchFieldBackgroundPressed", Role::kPanel},

    // --- Text ---------------------------------------------------------------
    {"kColorMenuItemForeground", Role::kForeground},
    {"kColorEdgeMenuItemSemitransparentForeground", Role::kForeground},
    {"kColorDialogForeground", Role::kForeground},
    {"kColorDropdownForeground", Role::kForeground},
    {"kColorTextfieldForeground", Role::kForeground},
    {"kColorTextfieldSelectionForeground", Role::kForeground},
    {"kColorLabelForeground", Role::kForeground},
    {"kColorInfoBarForeground", Role::kForeground},
    {"kColorLabelSelectionForeground", Role::kForeground},
    {"kColorPrimaryForeground", Role::kForeground},
    {"kColorTableForeground", Role::kForeground},
    {"kColorTreeNodeForeground", Role::kForeground},
    {"kColorFindBarForeground", Role::kForeground},
    {"kColorToolbarText", Role::kForeground},
    {"kColorToolbarTextDefault", Role::kForeground},
    {"kColorToolbarButtonText", Role::kForeground},
    {"kColorToolbarSearchFieldForeground", Role::kForeground},
    {"kColorToolbarSearchFieldTextColor", Role::kForeground},
    {"kColorToastForeground", Role::kForeground},
    {"kColorStatusBubbleForegroundFrameActive", Role::kForeground},
    {"kColorStatusBubbleForegroundFrameInactive", Role::kForeground},
    {"kColorBookmarkBarForeground", Role::kForeground},
    {"kColorPageInfoForeground", Role::kForeground},
    {"kColorEdgeOmniboxResultsText", Role::kForeground},
    {"kColorEdgeOmniboxResultsTextHovered", Role::kForeground},
    {"kColorSecondaryForeground", Role::kForegroundMuted},
    {"kColorLabelForegroundSecondary", Role::kForegroundMuted},
    {"kColorMenuItemForegroundSecondary", Role::kForegroundMuted},
    {"kColorMenuItemForegroundSecondaryHovered", Role::kForegroundMuted},
    {"kColorEdgeMenuItemSemitransparentMinorTextForeground",
     Role::kForegroundMuted},
    {"kColorTextfieldForegroundPlaceholder", Role::kForegroundMuted},
    {"kColorToolbarSearchFieldForegroundPlaceholder", Role::kForegroundMuted},
    {"kColorPageInfoSubtitleForeground", Role::kForegroundMuted},
    {"kColorEdgeOmniboxResultsTextDimmedHovered", Role::kForegroundMuted},

    // --- Labels: amber ------------------------------------------------------
    {"kColorTextfieldForegroundLabel", Role::kLabel},
    {"kColorEdgeMenuHeader", Role::kLabel},
    {"kColorEdgeMenuItemSemitransparentHeaderForeground", Role::kLabel},
    {"kColorTableHeaderForeground", Role::kLabel},
    {"kColorSliderThumb", Role::kLabel},
    {"kColorSliderThumbMinimal", Role::kLabel},

    // --- What is lit: icons, links, values, the focus ring ------------------
    {"kColorIcon", Role::kOn},
    {"kColorIconHovered", Role::kOn},
    {"kColorMenuIcon", Role::kOn},
    {"kColorEdgeMenuIconHovered", Role::kOn},
    {"kColorEdgeMenuIconPressed", Role::kOn},
    {"kColorToolbarButtonIcon", Role::kOn},
    {"kColorToolbarButtonIconDefault", Role::kOn},
    {"kColorToolbarButtonIconHovered", Role::kOn},
    {"kColorToolbarButtonIconPressed", Role::kOn},
    {"kColorFindBarButtonIcon", Role::kOn},
    {"kColorFindBarButtonIconHovered", Role::kOn},
    {"kColorTextfieldForegroundIcon", Role::kOn},
    {"kColorToolbarSearchFieldIcon", Role::kOn},
    {"kColorBookmarkButtonIcon", Role::kOn},
    {"kColorBookmarkFolderIcon", Role::kOn},
    {"kColorLocationBarClearAllButtonIcon", Role::kOn},
    {"kColorEdgeOmniboxPageActionIcon", Role::kOn},
    {"kColorEdgeOmniboxPageActionIconHovered", Role::kOn},
    {"kColorEdgeOmniboxPageActionIconPressed", Role::kOn},
    {"kColorEdgeOmniboxResultsIconHovered", Role::kOn},
    {"kColorEdgePageActionIconFilled", Role::kOn},
    {"kColorLinkForeground", Role::kOn},
    {"kColorLinkForegroundDefault", Role::kOn},
    {"kColorLinkForegroundPressed", Role::kOn},
    {"kColorLinkForegroundPressedDefault", Role::kOn},
    {"kColorEdgeLinkForegroundHovered", Role::kOn},
    {"kColorButtonForeground", Role::kOn},
    {"kColorButtonForegroundTonal", Role::kOn},
    {"kColorMenuItemForegroundHighlighted", Role::kOn},
    {"kColorMenuItemForegroundSelected", Role::kOn},
    {"kColorDropdownForegroundSelected", Role::kOn},
    {"kColorTableForegroundSelectedFocused", Role::kOn},
    {"kColorTableForegroundSelectedUnfocused", Role::kOn},
    {"kColorTreeNodeForegroundSelectedFocused", Role::kOn},
    {"kColorTreeNodeForegroundSelectedUnfocused", Role::kOn},
    {"kColorChipForegroundSelected", Role::kOn},
    {"kColorChipIcon", Role::kOn},
    {"kColorSegmentedButtonForegroundChecked", Role::kOn},
    {"kColorToggleButtonThumbOn", Role::kOn},
    {"kColorToggleButtonThumbOnHover", Role::kOn},
    {"kColorFocusableBorderFocused", Role::kOn},
    {"kColorMenuItemFocusRing", Role::kOn},
    {"kColorSegmentedButtonFocus", Role::kOn},
    {"kColorEdgeOmniboxFocusRing", Role::kOn},
    {"kColorEdgeOmniboxBoldFocusRing", Role::kOn},

    // --- Idle: strokes, rules, disabled marks (teal / slate) ----------------
    {"kColorIconDisabled", Role::kOff},
    {"kColorIconSecondary", Role::kOff},
    {"kColorMenuIconDisabled", Role::kOff},
    {"kColorToolbarButtonIconDisabled", Role::kOff},
    {"kColorToolbarButtonIconInactive", Role::kOff},
    {"kColorEdgeToolbarButtonForegroundDisabled", Role::kOff},
    {"kColorButtonBorder", Role::kOff},
    {"kColorButtonBorderDisabled", Role::kOff},
    {"kColorButtonForegroundDisabled", Role::kOff},
    {"kColorEdgeButtonForegroundDisabled", Role::kOff},
    {"kColorLabelForegroundDisabled", Role::kOff},
    {"kColorTextfieldForegroundDisabled", Role::kOff},
    {"kColorMenuItemForegroundDisabled", Role::kOff},
    {"kColorMenuSeparator", Role::kOff},
    {"kColorSeparator", Role::kOff},
    {"kColorTableHeaderSeparator", Role::kOff},
    {"kColorBubbleBorder", Role::kFrame},
    {"kColorMenuBorder", Role::kFrame},
    {"kColorBubbleFooterBorder", Role::kFrame},
    {"kColorBubbleBorderWithShadow", Role::kFrame},
    {"kColorBubbleBorderWithThickBorder", Role::kFrame},
    {"kColorTextfieldOutline", Role::kOff},
    {"kColorTextfieldOutlineDisabled", Role::kOff},
    {"kColorComboboxContainerOutline", Role::kOff},
    {"kColorFocusableBorderUnfocused", Role::kOff},
    {"kColorLocationBarBorder", Role::kOff},
    {"kColorLocationBarBorderOpaque", Role::kOff},
    {"kColorLocationBarBorderOnMismatch", Role::kOff},
    {"kColorEdgeOmniboxResultsBorder", Role::kOff},
    {"kColorEdgeOmniboxSeparator", Role::kOff},
    {"kColorChipBorder", Role::kOff},
    {"kColorSegmentedButtonBorder", Role::kOff},
    {"kColorSliderTrack", Role::kOff},
    {"kColorSliderTrackMinimal", Role::kOff},
    {"kColorToggleButtonThumbOff", Role::kOff},
    {"kColorToggleButtonThumbOffDisabled", Role::kOff},
    {"kColorRadioButtonForegroundUnchecked", Role::kOff},
    {"kColorRadioButtonForegroundDisabled", Role::kOff},
    {"kColorCheckboxOutlineDisabled", Role::kOff},
    {"kColorBookmarkBarSeparator", Role::kOff},
    {"kColorBookmarkBarSeparatorChromeRefresh", Role::kOff},
    {"kColorToolbarSeparator", Role::kOff},
    {"kColorToolbarExtensionSeparatorEnabled", Role::kOff},
    {"kColorToolbarExtensionSeparatorDisabled", Role::kOff},

    // --- A lit fill: the primary button, progress ---------------------------
    {"kColorButtonBackgroundProminent", Role::kOnFill},
    {"kColorButtonBackgroundProminentFocused", Role::kOnFill},
    {"kColorProgressBar", Role::kOnFill},
    {"kColorButtonForegroundProminent", Role::kInk},
    // Not kColorEdgePrimaryButtonForeground: Edge's own primary button (the
    // password bubble's "Update") fills with Edge's accent, which no name here
    // reaches, so ink on it was dark text on blue. Edge's pair stays whole.
    {"kColorCheckboxCheck", Role::kInk},

    // --- State on a lit control: a faint cyan fill --------------------------
    {"kColorToggleButtonTrackOn", Role::kOnFillWash},
    {"kColorButtonBackgroundTonal", Role::kOnFillWash},
    {"kColorButtonBackgroundTonalFocused", Role::kOnFillWash},
    {"kColorChipBackgroundSelected", Role::kOnFillWash},

    // --- Marks: the checkbox's red square, the picked radio -----------------
    {"kColorCheckboxContainer", Role::kAccent},
    {"kColorCheckboxOutline", Role::kAccent},
    {"kColorCheckboxForegroundChecked", Role::kAccent},
    {"kColorCheckboxForegroundUnchecked", Role::kAccent},
    {"kColorRadioButtonForegroundChecked", Role::kAccent},

    // --- The wash behind a hovered or selected row --------------------------
    {"kColorMenuItemBackgroundSelected", Role::kHover},
    {"kColorMenuItemBackgroundHighlighted", Role::kHover},
    {"kColorMenuSelectionBackground", Role::kHover},
    {"kColorMenuButtonBackgroundSelected", Role::kHover},
    {"kColorEdgeMenuItemBackgroundPressed", Role::kHover},
    {"kColorEdgeMenuItemSemitransparentBackgroundSelected", Role::kHover},
    {"kColorDropdownBackgroundSelected", Role::kHover},
    {"kColorTableBackgroundSelectedFocused", Role::kHover},
    {"kColorTableBackgroundSelectedUnfocused", Role::kHover},
    {"kColorTableRowHighlight", Role::kHover},
    {"kColorTreeNodeBackgroundSelectedFocused", Role::kHover},
    {"kColorTreeNodeBackgroundSelectedUnfocused", Role::kHover},
    {"kColorTreeNodeBackgroundHovered", Role::kHover},
    {"kColorToolbarInkDropHover", Role::kHover},
    {"kColorToolbarInkDrop", Role::kHover},
    {"kColorHoverButtonBackgroundHovered", Role::kHover},
    {"kColorToolbarBackgroundSubtleEmphasisHovered", Role::kHover},
    {"kColorButtonHoverBackgroundText", Role::kHover},
    {"kColorChipBackgroundHover", Role::kHover},
    {"kColorComboboxInkDropHovered", Role::kHover},
    {"kColorToggleButtonHover", Role::kHover},
    {"kColorSegmentedButtonHover", Role::kHover},
    {"kColorTextfieldHover", Role::kHover},
    {"kColorTextfieldSelectionBackground", Role::kHover},
    {"kColorLabelSelectionBackground", Role::kHover},
    {"kColorEdgeOmniboxSwitchTabBackgroundHovered", Role::kHover},
    // A dialog's ordinary button under the pointer; Edge's own is a flat grey.
    {"kColorEdgeMDButtonHoverDefault", Role::kHover},

    // --- The omnibox: a text field in the kit's frame -----------------------
    {"kColorEdgeLocationBarBackgroundWhiteVariant", Role::kField},
    {"kColorEdgeLocationBarHoverBackgroundDarkerVariant", Role::kField},
    {"kColorEdgeLocationBarBackgroundGrayVariant", Role::kField},
    {"kColorEdgeLocationBarHoverBackgroundLighterVariant", Role::kField},
    {"kColorOmniboxResultsBackground", Role::kPanel},
    {"kColorEdgeLocationBarBorder", Role::kOff},
    {"kColorEdgeLocationBarBorderHovered", Role::kOn},
    {"kColorOmniboxText", Role::kOn},
    {"kColorOmniboxSelectionForeground", Role::kOnSelection},
    {"kColorOmniboxTextDimmed", Role::kForegroundMuted},
    {"kColorOmniboxSelectionBackground", Role::kSelection},
    {"kColorOmniboxBubbleOutline", Role::kOff},
    {"kColorOmniboxResultsBackgroundSelected", Role::kHover},
    {"kColorOmniboxResultsTextSelected", Role::kOn},
    {"kColorOmniboxResultsIcon", Role::kOn},
    {"kColorOmniboxResultsIconSelected", Role::kOn},
    {"kColorOmniboxResultsUrl", Role::kOn},
    {"kColorOmniboxSecurityChipDefault", Role::kOn},
    {"kColorOmniboxIconForegroundTonal", Role::kOn},
    {"kColorOmniboxIconBackgroundTonal", Role::kHover},
    {"kColorOmniboxChipBackground", Role::kHover},
    {"kColorOmniboxChipForegroundNormalVisibility", Role::kOn},
    {"kColorOmniboxChipForegroundNormalVisibilityHover", Role::kOn},
    {"kColorOmniboxChipForegroundNormalVisibilityPressed", Role::kOn},
    {"kColorEdgeVisualRefreshOmniboxSecurityChipDefaultBackground",
     Role::kHover},
    {"kColorEdgeOmniboxAppNotificationForeground", Role::kOn},
    {"kColorEdgeOmniboxAppNotificationIcon", Role::kOn},

    // --- The frame around the page and the toolbar's own washes -------------
    {"kColorEdgeWebViewBorder", Role::kFrame},
    {"kColorEdgeInfoBarOutline", Role::kFrame},
    {"kColorToolbarContentAreaSeparator", Role::kOff},
    {"kColorToolbarBackgroundSubtleEmphasis", Role::kHover},
    {"kColorEdgeCopilotToolbarLabelButtonBackground", Role::kHover},
    {"kColorEdgeCopilotToolbarLabelButtonBackgroundHovered", Role::kHover},
    {"kColorEdgeCopilotToolbarLabelButtonBackgroundPressed", Role::kHover},
    {"kColorNewTabButtonInkDropFrameActive", Role::kHover},
    {"kColorNewTabButtonInkDropFrameInactive", Role::kHover},
    {"kColorCaptionButtonForegroundActive", Role::kOn},
    {"kColorCaptionButtonForegroundInactive", Role::kOff},
    {"kColorEdgeTypographyForegroundDisabled", Role::kOff},

    // --- Errors -------------------------------------------------------------
    {"kColorTextfieldOutlineInvalid", Role::kAlert},
    {"kColorTextfieldFilledForegroundInvalid", Role::kAlertText},
    {"kColorTextfieldForegroundPlaceholderInvalid", Role::kAlertText},

    // --- Tooltips: never a cyan fill ----------------------------------------
    {"kColorTooltipBackground", Role::kTooltipBackground},
    {"kColorTooltipForeground", Role::kTooltipForeground},
    {"kColorEdgeTooltipForeground", Role::kTooltipForeground},
};

}  // namespace edgeplus::colour_roles
