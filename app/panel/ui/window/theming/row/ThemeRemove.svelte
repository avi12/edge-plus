<script lang="ts">
  import type { ThemeRow } from "#src/protocol.g.ts";
  import { Button, FluentGlyph, Flyout, FontIcon, StackPanel, TextBlock } from "winui-svelte/components";

  interface Props {
    theme: ThemeRow;
    onremove: (() => void) | null;
    shouldConfirmRemove: boolean;
    /** The default theme's row: its button only keeps the columns in line. */
    isFixed: boolean;
    isInUse: boolean;
    opacity: number;
  }

  const { theme, onremove, shouldConfirmRemove, isFixed, isInUse, opacity }: Props = $props();

  const isOwn = $derived(onremove !== null && !isFixed);
  const confirmDetail = $derived.by(() => {
    if (isInUse) {
      return "This uninstalls the theme from your Edge profile, and Edge goes back to its default theme.";
    }

    return "This uninstalls the theme from your Edge profile.";
  });
  let isConfirmOpen = $state(false);

  function confirmRemove() {
    isConfirmOpen = false;
    onremove?.();
  }
</script>

{#if shouldConfirmRemove}
  <Button
    style:opacity
    class="theme-row-remove"
    automationId="remove-{theme.id}"
    automationName="Remove {theme.name}"
    isEnabled={isOwn}
  >
    <FontIcon class="theme-row-icon" glyph={FluentGlyph.Cancel} />
    {#snippet flyout()}
      <Flyout bind:open={isConfirmOpen}>
        <StackPanel class="confirm">
          <TextBlock class="confirm-title">Remove {theme.name} from Edge?</TextBlock>
          <TextBlock class="confirm-detail">{confirmDetail}</TextBlock>
          <StackPanel class="confirm-buttons">
            <Button automationId="confirm-remove-{theme.id}" onclick={confirmRemove}>Remove</Button>
            <Button automationId="cancel-remove-{theme.id}" onclick={() => (isConfirmOpen = false)}>Cancel</Button>
          </StackPanel>
        </StackPanel>
      </Flyout>
    {/snippet}
  </Button>
{:else}
  <Button
    style:opacity
    class="theme-row-remove"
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

  .confirm {
    gap: 8px;
    max-width: 280px;
  }

  .confirm-title {
    -winui-based-on: BodyStrongTextBlockStyle;
  }

  .confirm-detail {
    color: var(--text-fill-color-secondary);
    text-wrap: wrap;
  }

  .confirm-buttons {
    flex-direction: row;
    gap: 8px;
  }
</style>
