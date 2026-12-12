<script lang="ts">
  import "../../style/visibility.css";
  import { transparentWhen } from "#src/window/style/visibility.ts";
  import RemoveConfirm from "./RemoveConfirm.svelte";
  import type { ThemeRow } from "#src/protocol.g.ts";
  import { Button, FluentGlyph, Flyout, FontIcon } from "winui-svelte/components";

  interface Props {
    theme: ThemeRow;
    onremove: (() => void) | null;
    shouldConfirmRemove: boolean;
    /** The default theme's row: its button only keeps the columns in line. */
    isFixed: boolean;
    isInUse: boolean;
  }

  const { theme, onremove, shouldConfirmRemove, isFixed, isInUse }: Props = $props();

  const isOwn = $derived(onremove !== null && !isFixed);
  let isConfirmOpen = $state(false);

  function confirmRemove() {
    isConfirmOpen = false;
    onremove?.();
  }
</script>

{#if shouldConfirmRemove}
  <Button
    class="theme-row-remove {transparentWhen(isFixed)}"
    automationId="remove-{theme.id}"
    automationName="Remove {theme.name}"
    isEnabled={isOwn}
  >
    <FontIcon class="theme-row-icon" glyph={FluentGlyph.Cancel} />
    {#snippet flyout()}
      <Flyout bind:open={isConfirmOpen}>
        <RemoveConfirm {isInUse} oncancel={() => (isConfirmOpen = false)} onconfirm={confirmRemove} {theme} />
      </Flyout>
    {/snippet}
  </Button>
{:else}
  <Button
    class="theme-row-remove {transparentWhen(isFixed)}"
    automationId="remove-{theme.id}"
    automationName="Remove {theme.name}"
    isEnabled={isOwn}
    onclick={() => onremove?.()}
  >
    <FontIcon class="theme-row-icon" glyph={FluentGlyph.Cancel} />
  </Button>
{/if}

<style>
  .theme-row-icon {
    font-size: 12px;
  }

  .theme-row-remove {
    grid-column: 4;
    margin-left: 8px;
  }
</style>
