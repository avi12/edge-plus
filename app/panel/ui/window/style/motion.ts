import { UISettings } from "winui-svelte/bindings/windows/ui/view-management/UISettings";

const uiSettings = new UISettings();

/**
 * How long a transition of `milliseconds` runs: none while Windows' "Animation effects" switch is off
 * (the same switch the CSS `prefers-reduced-motion` keyword follows), so a change just happens.
 * Read at each transition, so flipping the switch needs no restart.
 */
export function motionDuration(milliseconds: number): number {
  return uiSettings.animationsEnabled ? milliseconds : 0;
}
