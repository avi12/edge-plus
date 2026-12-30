<script lang="ts">
  import type { CardView } from "#src/protocol.g.ts";
  import { createCardSwitch } from "#src/window/host/card-switch.svelte.ts";
  import { featureTitle } from "#src/window/wording/shared-wording.ts";
  import type { Snippet } from "svelte";
  import { FontIcon, StackPanel, TextBlock, ToggleButton } from "winui-svelte/components";

  interface Props {
    card: CardView;
    /** What it says; the feature's title is its name for a screen reader. */
    children: Snippet;
  }

  const { card, children }: Props = $props();
  const cardSwitch = createCardSwitch(() => card);
</script>

<ToggleButton
  class="chip"
  automationId="switch-{card.key}"
  automationName={featureTitle(card.key)}
  isEnabled={!card.isLocked}
  bind:isChecked={cardSwitch.isOn}
>
  <StackPanel class="chip-content">
    {#if cardSwitch.isOn}
      <FontIcon class="chip-check" glyph="CheckMark" />
    {/if}
    <TextBlock>{@render children()}</TextBlock>
  </StackPanel>
</ToggleButton>

<style>
  .chip {
    min-height: 0;
    padding: 4px 12px;
    border-radius: 14px;
  }

  .chip-content {
    flex-direction: row;
    gap: 6px;
  }

  .chip-check {
    align-self: center;
    font-size: 12px;
  }
</style>
