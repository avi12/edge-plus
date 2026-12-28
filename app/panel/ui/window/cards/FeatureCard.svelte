<script lang="ts">
  import CardDescription from "./CardDescription.svelte";
  import CardFrame from "./CardFrame.svelte";
  import CardTitle from "./CardTitle.svelte";
  import type { CardHold, CardView } from "#src/protocol.g.ts";
  import { runAndReport, usePanel } from "#src/window/host/panel.svelte.ts";
  import { edgeLead, featureTitle } from "#src/window/wording/shared-wording.ts";
  import type { Snippet } from "svelte";
  import { type GlyphInput, ToggleSwitch } from "winui-svelte/components";

  interface Props {
    card: CardView;
    glyph: GlyphInput;
    /** Only one of Edge+'s own cards needs it: a feature's title is the shared wording's. */
    title?: string;
    /** The description. */
    children: Snippet;
    body?: Snippet | undefined;
  }

  const { card, glyph, title, children, body }: Props = $props();
  const panel = usePanel();

  const cardTitle = $derived(title ?? featureTitle(card.key) ?? "");
  const note = $derived(card.hold === null ? "" : holdNote(card.hold));

  let isOn = $derived(card.isOn);

  function holdNote(hold: CardHold) {
    switch (hold.kind) {
      case "paused": {
        return `${edgeLead(hold.edge)} ${cardTitle} is paused until Edge+ supports this version.`;
      }
      case "unavailable": {
        return `${edgeLead(hold.edge)} ${cardTitle} is unavailable until Edge+ supports this version.`;
      }
      case "needs": {
        return `Turn on ${featureTitle(hold.feature)} to use this.`;
      }
    }
  }

  function flip(isNext: boolean) {
    isOn = isNext;
    void runAndReport({
      panel,
      action: {
        kind: "setSwitch",
        key: card.key,
        isOn: isNext
      }
    });
  }
</script>

<CardFrame {body} {glyph} {note}>
  <CardTitle>{cardTitle}</CardTitle>
  <CardDescription>{@render children()}</CardDescription>
  {#snippet end(label)}
    <ToggleSwitch
      class="card-switch"
      automationId="switch-{card.key}"
      automationLabeledBy={label.current}
      isEnabled={!card.isLocked}
      offContent=""
      onContent=""
      bind:isOn={() => isOn, flip}
    />
  {/snippet}
</CardFrame>

<style>
  .card-switch {
    min-width: 0;
  }
</style>
