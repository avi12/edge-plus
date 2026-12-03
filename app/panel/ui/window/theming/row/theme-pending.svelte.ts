import { onMount } from "svelte";

// From the click until Edge wears the theme and the row says "In use": a ring stands where the badge
// will be; a switch for the other Windows mode never says it, so the wait is also cut short.

/** The longest the wait for Edge shows. */
const PENDING_MILLISECONDS = 4000;
/** A theme added to be used at once is downloaded, installed and switched to by Edge, which takes longer. */
const NEW_THEME_PENDING_MILLISECONDS = 30_000;
/** The shortest it shows, so a fast switch does not flash it. */
const PENDING_MINIMUM_MILLISECONDS = 600;

/** What a row reads to know whether it still waits; call it while the row's component initialises. */
export function createThemePending({
  isWaitingFromTheStart,
  isSettled
}: {
  /** Read once, when the row mounts. */
  isWaitingFromTheStart: () => boolean;
  /** Whether Edge now wears the theme for a mode. */
  isSettled: () => boolean;
}) {
  let isPending = $state(false);
  let pendingLimit = $state(PENDING_MILLISECONDS);
  let hasShownLongEnough = $state(false);
  onMount(() => {
    if (isWaitingFromTheStart()) {
      pendingLimit = NEW_THEME_PENDING_MILLISECONDS;
      isPending = true;
    }
  });
  $effect(() => {
    const isDone = isPending && isSettled() && hasShownLongEnough;
    if (isDone) {
      isPending = false;
    }
  });
  $effect(() => {
    if (!isPending) {
      return;
    }

    hasShownLongEnough = false;
    const shortest = setTimeout(() => (hasShownLongEnough = true), PENDING_MINIMUM_MILLISECONDS);
    const longest = setTimeout(() => (isPending = false), pendingLimit);
    return () => {
      clearTimeout(shortest);
      clearTimeout(longest);
    };
  });

  return {
    get isPending() {
      return isPending;
    },
    get hasShownLongEnough() {
      return hasShownLongEnough;
    },
    start() {
      pendingLimit = PENDING_MILLISECONDS;
      isPending = true;
    }
  };
}
