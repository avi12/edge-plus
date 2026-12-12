import { FluentGlyph } from "winui-svelte/components";
import type { FluentGlyphValue } from "winui-svelte/components";

import type { ColorMode, ThemeBadge } from "#src/protocol.g.ts";
import { ColorModeName } from "#src/window/theming/theme-vocabulary.ts";

/** What each badge on a theme row says. */
export const BADGE_TEXT: Record<ThemeBadge, string> = {
  store: "Store",
  local: "Local",
  inUse: "In use",
  installedInEdge: "Installed in Edge",
  light: "Light",
  dark: "Dark"
};

/** The color modes a theme can be set for, in the order their buttons show. */
export const MODES: readonly ColorMode[] = [ColorModeName.light, ColorModeName.dark];

/** What each mode's button and badge say. */
export const MODE_TEXT: Record<ColorMode, string> = {
  light: "Light",
  dark: "Dark"
};

/** The glyph each mode's button and badge show. */
export const MODE_GLYPH: Record<ColorMode, FluentGlyphValue> = {
  light: FluentGlyph.Brightness,
  dark: FluentGlyph.QuietHours
};
