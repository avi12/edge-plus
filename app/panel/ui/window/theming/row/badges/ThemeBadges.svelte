<script lang="ts">
  import "../../../style/badge.css";
  import ThemeBadge from "./ThemeBadge.svelte";
  import { BADGE_TEXT } from "#src/window/theming/row/theme-row-vocabulary.ts";
  import type { ThemeRow } from "#src/protocol.g.ts";
  import { Presence, presenceOf } from "#src/window/style/presence.ts";
  import { ThemeBadgeName } from "#src/window/theming/theme-vocabulary.ts";
  import { Grid, ProgressRing, StackPanel, TextBlock } from "winui-svelte/components";

  // The classes are written out whole, since the stylesheet check reads them at build time.
  const LINE_CLASSES = {
    [Presence.IDLE]: "theme-row-badges badge-line",
    [Presence.OPEN]: "theme-row-badges badge-line badge-line-open",
    [Presence.CLOSED]: "theme-row-badges badge-line badge-line-closed"
  };
  const RING_CLASSES = {
    [Presence.IDLE]: "in-use-ring",
    [Presence.OPEN]: "in-use-ring in-use-ring-open",
    [Presence.CLOSED]: "in-use-ring in-use-ring-closed"
  };
  const BADGE_CLASSES = {
    [Presence.IDLE]: "badge badge-in-use",
    [Presence.OPEN]: "badge badge-in-use badge-in-use-open",
    [Presence.CLOSED]: "badge badge-in-use badge-in-use-closed"
  };
  const BADGE_AFTER_RING_CLASS = "badge badge-in-use badge-in-use-open badge-in-use-after-ring";
  const SLOT_CLASSES = {
    [Presence.IDLE]: "in-use-slot",
    [Presence.OPEN]: "in-use-slot in-use-slot-open",
    [Presence.CLOSED]: "in-use-slot in-use-slot-closed"
  };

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
  let hasShownRing = $state(false);
  // Whether each part has ever been shown: before that it rests hidden, after it fades out.
  let hasShownLine = $state(false);
  let hasShownBadge = $state(false);
  $effect(() => {
    if (isWaitingForInUse) {
      hasShownRing = true;
    } else if (!isInUse) {
      hasShownRing = false;
    }
  });
  $effect(() => {
    if (hasBadges) {
      hasShownLine = true;
    }
  });
  $effect(() => {
    if (isInUseShown) {
      hasShownBadge = true;
    }
  });

  // One state per part: resting hidden, open, or closed after having been open. The classes are
  // written out whole, since the stylesheet check reads them at build time.
  const lineClass = $derived(
    LINE_CLASSES[presenceOf({
      isOpen: hasBadges,
      hasBeenOpen: hasShownLine 
    })]
  );
  const ringClass = $derived(
    RING_CLASSES[presenceOf({
      isOpen: isWaitingForInUse,
      hasBeenOpen: hasShownRing 
    })]
  );
  const isFollowingRing = $derived(hasShownRing && isInUseShown);
  const badgeClass = $derived(
    isFollowingRing ? BADGE_AFTER_RING_CLASS : BADGE_CLASSES[presenceOf({
      isOpen: isInUseShown,
      hasBeenOpen: hasShownBadge 
    })]
  );
  const isSlotOpen = $derived(isInUseShown || isWaitingForInUse);
  const hasShownSlot = $derived(hasShownBadge || hasShownRing);
  const slotClass = $derived(
    SLOT_CLASSES[presenceOf({
      isOpen: isSlotOpen,
      hasBeenOpen: hasShownSlot 
    })]
  );
</script>

<!-- The default theme's only badge is "In use": its line slides open and shut, so the rows below glide.
     Everything stays mounted and a class switches state, so the exits play in CSS alone. -->
<StackPanel class={lineClass}>
  {#each listedBadges as badge (badge)}
    <ThemeBadge {badge} {theme} />
  {/each}
  <!-- One cell for the ring and the badge, so the ring fades out where "In use" fades in. -->
  <Grid class={slotClass}>
    <border class={ringClass}>
      <ProgressRing class="in-use-spinner" isActive={isWaitingForInUse} />
    </border>
    <border class={badgeClass}>
      <TextBlock class="badge-in-use-text">{BADGE_TEXT.inUse}</TextBlock>
    </border>
  </Grid>
</StackPanel>

<style>
  /* Waiting for a first badge: no room taken. */
  .badge-line {
    overflow: hidden;
    height: 0;
    opacity: 0;
  }

  .badge-line-open {
    height: auto;
    opacity: 1;
    animation: badge-line-in 250ms ease-out backwards;
  }

  .badge-line-closed {
    animation: badge-line-out 250ms ease-in forwards;
  }

  /* A badge's line: 18px of badge and its 2px margin. */
  @keyframes badge-line-in {
    from {
      height: 0;
      opacity: 0;
    }

    to {
      height: 20px;
      opacity: 1;
    }
  }

  @keyframes badge-line-out {
    from {
      height: 20px;
      opacity: 1;
    }

    to {
      height: 0;
      opacity: 0;
    }
  }

  .in-use-slot {
    width: 0;
    height: 20px;
  }

  .in-use-slot-open {
    width: 44px;
  }

  .in-use-slot-closed {
    animation: in-use-slot-out 250ms ease-in forwards;
  }

  @keyframes in-use-slot-out {
    from {
      width: 44px;
    }

    to {
      width: 0;
    }
  }

  .in-use-ring,
  .badge-in-use {
    opacity: 0;
  }

  .in-use-ring-open,
  .badge-in-use-open {
    opacity: 1;
    animation: part-in 250ms ease-out backwards;
  }

  .in-use-ring-closed,
  .badge-in-use-closed {
    animation: part-out 250ms ease-in forwards;
  }

  /* The badge that follows the ring waits for the ring to fade out. */
  .badge-in-use-after-ring {
    animation-delay: 250ms;
  }

  @keyframes part-in {
    from {
      opacity: 0;
    }

    to {
      opacity: 1;
    }
  }

  @keyframes part-out {
    from {
      opacity: 1;
    }

    to {
      opacity: 0;
    }
  }

  /* Windows' "Animation effects" switch is off. */
  @media (prefers-reduced-motion: reduce) {
    .badge-line-open,
    .badge-line-closed,
    .in-use-slot-closed,
    .in-use-ring-open,
    .in-use-ring-closed,
    .badge-in-use-open,
    .badge-in-use-closed {
      animation-duration: 0ms;
      animation-delay: 0ms;
    }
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
