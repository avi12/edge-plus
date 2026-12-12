<script lang="ts">
  import "../../../style/badge.css";
  import { BADGE_MILLISECONDS, slideLine } from "./badge-motion.ts";
  import ThemeBadge from "./ThemeBadge.svelte";
  import { BADGE_TEXT } from "#src/window/theming/row/theme-row-vocabulary.ts";
  import type { ThemeRow } from "#src/protocol.g.ts";
  import { ThemeBadgeName } from "#src/window/theming/theme-vocabulary.ts";
  import { motionDuration } from "#src/window/style/motion.ts";
  import { fade } from "svelte/transition";
  import { Grid, ProgressRing, StackPanel, TextBlock } from "winui-svelte/components";

  interface Props {
    theme: ThemeRow;
    isInUse: boolean;
    /** The "In use" badge has not come yet: a ring takes its place until Edge wears the theme. */
    isWaitingForInUse: boolean;
  }

  const { theme, isInUse, isWaitingForInUse }: Props = $props();

  const listedBadges = $derived(
    theme.badges.filter(
      badge => badge !== ThemeBadgeName.light && badge !== ThemeBadgeName.dark && badge !== ThemeBadgeName.inUse
    )
  );
  const isInUseShown = $derived(isInUse && !isWaitingForInUse);
  const hasBadges = $derived(listedBadges.length > 0 || isInUseShown || isWaitingForInUse);

  // The badge that follows the ring waits for the ring to fade out, so the two never show together.
  let hasShownRing = false;
  $effect(() => {
    if (isWaitingForInUse) {
      hasShownRing = true;
    } else if (!isInUse) {
      hasShownRing = false;
    }
  });
  function inUseDelay() {
    if (hasShownRing) {
      return BADGE_MILLISECONDS;
    }

    return 0;
  }
</script>

<!-- The default theme's only badge is "In use": its line slides open and shut, so the rows below glide. -->
{#if hasBadges}
  <border transition:slideLine={{ duration: motionDuration(BADGE_MILLISECONDS) }}>
    <StackPanel class="theme-row-badges">
      {#each listedBadges as badge (badge)}
        <ThemeBadge {badge} {theme} />
      {/each}
      <!-- One cell for the ring and the badge, so the ring fades out where "In use" fades in. Each has its
           own block, so the fade plays when it comes or goes, and not when the row is made. -->
      {#if isInUseShown || isWaitingForInUse}
        <Grid class="in-use-slot">
          {#if isWaitingForInUse}
            <border class="in-use-ring" transition:fade|global={{ duration: motionDuration(BADGE_MILLISECONDS) }}>
              <ProgressRing class="in-use-spinner" isActive />
            </border>
          {/if}
          {#if isInUseShown}
            <border
              class="badge badge-in-use" in:fade|global={{
                duration: BADGE_MILLISECONDS,
                delay: inUseDelay()
              }} out:fade|global={{ duration: BADGE_MILLISECONDS }}>
              <TextBlock class="badge-in-use-text">{BADGE_TEXT.inUse}</TextBlock>
            </border>
          {/if}
        </Grid>
      {/if}
    </StackPanel>
  </border>
{/if}

<style>
  .theme-row-badges {
    flex-direction: row;
    gap: 4px;
    margin-top: 2px;
  }

  .in-use-slot {
    min-width: 44px;
    height: 20px;
  }

  .in-use-spinner {
    width: 16px;
    height: 16px;
    color: var(--text-fill-color-primary);
  }

  .in-use-ring {
    align-self: center;
    justify-self: center;
  }
</style>
