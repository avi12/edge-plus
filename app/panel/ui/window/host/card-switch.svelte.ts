import type { CardView } from "#src/protocol.g.ts";

import { runAndReport, usePanel } from "./panel.svelte.ts";

/**
 * The switch of a card, for the control that shows it: what the core says, or
 * what the user just set until the core answers. Call it while the component
 * initialises.
 */
export function createCardSwitch(card: () => CardView) {
  const panel = usePanel();
  let isOn = $derived(card().isOn);

  return {
    get isOn() {
      return isOn;
    },
    set isOn(isNext) {
      isOn = isNext;
      void runAndReport({
        panel,
        action: {
          kind: "setSwitch",
          key: card().key,
          isOn: isNext
        }
      });
    }
  };
}
