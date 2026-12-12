<script lang="ts">
  import "#src/window/style/badge.css";
  import { MODE_GLYPH, MODE_TEXT, MODES } from "#src/window/theming/row/theme-row-vocabulary.ts";
  import type { ThemeReveal } from "./theme-reveal.svelte.ts";
  import type { ColorMode, ThemeRow } from "#src/protocol.g.ts";
  import { Border, Button, FontIcon, Grid, StackPanel, TextBlock } from "winui-svelte/components";

  interface Props {
    theme: ThemeRow;
    reveal: ThemeReveal;
    onassign: (mode: ColorMode) => void;
  }

  const { theme, reveal, onassign }: Props = $props();
</script>

<StackPanel class="theme-row-modes">
  {#each MODES as mode (mode)}
    <Grid class="mode-slot">
      <Border class="badge badge-in-use mode-badge" opacity={reveal.badgeOpacity(mode)}>
        <StackPanel class="mode-content">
          <FontIcon class="mode-badge-icon" glyph={MODE_GLYPH[mode]} />
          <TextBlock class="badge-in-use-text">{MODE_TEXT[mode]}</TextBlock>
        </StackPanel>
      </Border>
      <Button
        class="mode-button"
        automationId="assign-{mode}-{theme.id}"
        automationName="Use {theme.name} when Windows is {mode}"
        onclick={() => onassign(mode)}
        opacity={reveal.buttonOpacity(mode)}
      >
        <StackPanel class="mode-content">
          <FontIcon class="mode-icon" glyph={MODE_GLYPH[mode]} />
          <TextBlock class="badge-text">{MODE_TEXT[mode]}</TextBlock>
        </StackPanel>
      </Button>
    </Grid>
  {/each}
</StackPanel>

<style>
  .theme-row-modes {
    flex-direction: row;
    grid-column: 3;
    gap: 4px;
    align-self: center;
    margin-left: 8px;
  }

  .mode-slot {
    width: 72px;
  }

  .mode-badge {
    justify-self: stretch;
    pointer-events: none;
    transition: opacity 150ms;
  }

  .mode-badge-icon {
    align-self: center;
    color: var(--text-on-accent-fill-color-primary);
    font-size: 10px;
  }

  .mode-button {
    justify-self: stretch;
    min-height: 0;
    padding: 1px 6px;
    transition: opacity 150ms;
  }

  .mode-content {
    flex-direction: row;
    gap: 4px;
    align-self: center;
    justify-self: center;
  }

  .mode-icon {
    align-self: center;
    color: var(--text-fill-color-secondary);
    font-size: 10px;
  }
</style>
