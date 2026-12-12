import { cubicOut } from "svelte/easing";

/** WinUI's normal motion duration. */
export const BADGE_MILLISECONDS = 250;
/** A badge's line: 18px of badge and its 2px margin. A node WinUI has not laid out yet measures 0. */
const BADGE_LINE_HEIGHT = 20;

/** Svelte's slide, but a node not yet measured opens to a known height instead of not moving. */
export function slideLine(
  node: Element,
  { duration, minimumHeight = BADGE_LINE_HEIGHT }: { duration: number; minimumHeight?: number }
) {
  const measured = Number.parseFloat(getComputedStyle(node).height);
  const height = Math.max(measured, minimumHeight);
  return {
    duration,
    easing: cubicOut,
    css: (progress: number) => `overflow: hidden; opacity: ${progress}; height: ${progress * height}px`
  };
}
