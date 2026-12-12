<script lang="ts">
  import { createThemePending } from "./theme-pending.svelte.ts";
  import { createThemeReveal } from "./modes/theme-reveal.svelte.ts";
  import { MODES } from "./theme-row-vocabulary.ts";
  import { ThemeBadgeName } from "#src/window/theming/theme-vocabulary.ts";
  import ThemeBadges from "./badges/ThemeBadges.svelte";
  import ThemeModeButtons from "./modes/ThemeModeButtons.svelte";
  import ThemeRemove from "./ThemeRemove.svelte";
  import type { ColorMode, ThemeRow } from "#src/protocol.g.ts";
  import { Border, FluentGlyph, FontIcon, Grid, StackPanel, TextBlock } from "winui-svelte/components";

  interface Props {
    theme: ThemeRow;
    onremove: (() => void) | null;
    onassign: (mode: ColorMode) => void;
    canReorder?: boolean;
    shouldConfirmRemove?: boolean;
    /** The default theme's row: it cannot be dragged or removed, and keeps its columns in line with the others. */
    isFixed?: boolean;
    /** The row was added just now. */
    isNew?: boolean;
    /** The theme was added to be used at once (Shift): the row waits for Edge to wear it. */
    isUsedNow?: boolean;
  }

  const {
    theme,
    onremove,
    onassign,
    canReorder = false,
    shouldConfirmRemove = false,
    isFixed = false,
    isNew = false,
    isUsedNow = false
  }: Props = $props();

  const SHOWN = 1;
  const HIDDEN = 0;
  function isAssigned(mode: ColorMode) {
    return theme.badges.includes(mode);
  }

  // The button stays enabled once it is the badge: a disabled control loses focus, and WinUI hands it to the
  // next row's button, which reveals that row.
  function assign(mode: ColorMode) {
    if (!isAssigned(mode)) {
      pending.start();
      onassign(mode);
    }
  }

  const reveal = createThemeReveal(isAssigned);
  const pending = createThemePending({
    isWaitingFromTheStart: () => isNew && isUsedNow && !isInUse,
    isSettled: () => MODES.some(isAssigned) && isInUse
  });

  const sideOpacity = $derived.by(() => {
    if (isFixed) {
      return HIDDEN;
    }

    return SHOWN;
  });
  const isInUse = $derived(theme.badges.includes(ThemeBadgeName.inUse));
  const isWaitingForInUse = $derived(pending.isPending && (!isInUse || !pending.hasShownLongEnough));
</script>

<Grid
  class="theme-row"
  automationName={theme.name}
  ongotfocus={() => (reveal.setFocused(true))}
  onlostfocus={() => (reveal.setFocused(false))}
  onpointerentered={() => (reveal.setHovered(true))}
  onpointerexited={() => (reveal.setHovered(false))}
>
  {#if canReorder}
    <Border class="theme-row-grip">
      <FontIcon style:opacity={sideOpacity} class="theme-row-icon" glyph={FluentGlyph.GripperBarHorizontal} />
    </Border>
  {/if}
  <StackPanel class="theme-row-main">
    <Border class="theme-row-name">
      <TextBlock class="theme-row-title" textReadingOrder="DetectFromContent">{theme.name}</TextBlock>
    </Border>
    <ThemeBadges {isInUse} {isWaitingForInUse} {theme} />
  </StackPanel>
  <ThemeModeButtons onassign={assign} {reveal} {theme} />
  <ThemeRemove {isFixed} {isInUse} {onremove} opacity={sideOpacity} {shouldConfirmRemove} {theme} />
</Grid>

<style>
  .theme-row {
    grid-template-columns: auto 1fr auto auto;
    padding: 0 4px;
    background: transparent;
  }

  .theme-row-icon {
    font-size: 12px;
  }

  .theme-row-grip {
    align-self: center;
    padding-right: 8px;
    cursor: move;
  }

  .theme-row-main {
    grid-column: 2;
    align-self: center;
    padding: 4px 0;
  }

  .theme-row-title {
    text-wrap: wrap;
    -winui-based-on: BodyTextBlockStyle;
  }
</style>
