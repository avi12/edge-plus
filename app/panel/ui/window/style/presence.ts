/** Where a part that animates in and out stands: not shown yet, open, or closed after having been open. */
export const Presence = {
  IDLE: "idle",
  OPEN: "open",
  CLOSED: "closed"
} as const;

export type PresenceName = (typeof Presence)[keyof typeof Presence];

/** The state of a part that stays mounted, so its CSS exit can play. */
export function presenceOf({ isOpen, hasBeenOpen }: { isOpen: boolean; hasBeenOpen: boolean }) {
  if (isOpen) {
    return Presence.OPEN;
  }

  if (hasBeenOpen) {
    return Presence.CLOSED;
  }

  return Presence.IDLE;
}
