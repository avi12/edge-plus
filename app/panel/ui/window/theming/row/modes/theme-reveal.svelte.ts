import type { ColorMode } from "#src/protocol.g.ts";

// A row's mode buttons show while it is hovered or holds the focus; a mode the theme is set for shows its
// badge in the button's place.
// A property, not `style:opacity`: with an opacity transition WinUI fades in a Style-set opacity but
// leaves it at 1 when the Style is swapped back, so the buttons would never hide again.
// The badge fades out of the row that loses it; the button of the row that gains it becomes the badge in place.

const SHOWN = 1;
const HIDDEN = 0;

/** The opacities of a row's mode badges and buttons; call it while the row's component initialises. */
export function createThemeReveal(isAssigned: (mode: ColorMode) => boolean) {
  let isHovered = $state(false);
  let hasFocus = $state(false);
  const isRevealed = $derived(isHovered || hasFocus);

  return {
    setHovered(isOver: boolean) {
      isHovered = isOver;
    },
    setFocused(isWithin: boolean) {
      hasFocus = isWithin;
    },
    badgeOpacity(mode: ColorMode) {
      if (isAssigned(mode)) {
        return SHOWN;
      }

      return HIDDEN;
    },
    buttonOpacity(mode: ColorMode) {
      const isShown = !isAssigned(mode) && isRevealed;
      if (isShown) {
        return SHOWN;
      }

      return HIDDEN;
    }
  };
}

/** What `createThemeReveal` returns, for a component that shows the row's mode buttons. */
export type ThemeReveal = ReturnType<typeof createThemeReveal>;
