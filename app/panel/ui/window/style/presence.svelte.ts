// Parts that animate in and out stay mounted, so their CSS exit can play: each
// rests hidden until first shown, then is open, or closed after having been open.
// A component maps the state to classes written out whole (the stylesheet check
// reads them at build time).

/** Where a part that animates in and out stands: not shown yet, open, or closed after having been open. */
export const Presence = {
  IDLE: "idle",
  OPEN: "open",
  CLOSED: "closed"
} as const;

/** The state of a part from whether it is open now and whether it ever was. */
export function presenceOf({ isOpen, hasBeenOpen }: { isOpen: boolean; hasBeenOpen: boolean }) {
  if (isOpen) {
    return Presence.OPEN;
  }

  if (hasBeenOpen) {
    return Presence.CLOSED;
  }

  return Presence.IDLE;
}

/** The presence of a part open while `isOpen` holds; call it while the component initialises. */
export function createPresence(isOpen: () => boolean) {
  let hasBeenOpen = $state(false);
  $effect(() => {
    if (isOpen()) {
      hasBeenOpen = true;
    }
  });

  return {
    get hasBeenOpen() {
      return hasBeenOpen;
    },
    get name() {
      return presenceOf({
        isOpen: isOpen(),
        hasBeenOpen
      });
    }
  };
}

/**
 * A line that shows `text` while it is not empty: the last text stays in it while it closes, after `text` was
 * cleared. Call it while the component initialises.
 */
export function createHeldText(text: () => string) {
  let heldText = $state("");
  $effect(() => {
    const current = text();
    if (current.length > 0) {
      heldText = current;
    }
  });

  return {
    get text() {
      return heldText;
    },
    get name() {
      return presenceOf({
        isOpen: text().length > 0,
        hasBeenOpen: heldText.length > 0
      });
    }
  };
}
