<script lang="ts">
  import { Presence, presenceOf } from "#src/window/style/presence.ts";
  import { TextBlock } from "winui-svelte/components";

  const LINE_CLASSES = {
    [Presence.IDLE]: "error-line",
    [Presence.OPEN]: "error-line error-line-open",
    [Presence.CLOSED]: "error-line error-line-closed"
  };

  interface Props {
    /** The refusal to show; empty when there is none. */
    message: string;
  }

  const { message }: Props = $props();

  // The last refusal stays in the block while it fades away, after it has been cleared.
  let shownMessage = $state("");
  $effect(() => {
    if (message.length > 0) {
      shownMessage = message;
    }
  });
  const isOpen = $derived(message.length > 0);
  const hasShown = $derived(shownMessage.length > 0);
  const lineClass = $derived(
    LINE_CLASSES[presenceOf({
      isOpen,
      hasBeenOpen: hasShown 
    })]
  );
</script>

<border class={lineClass}>
  <TextBlock class="error">{shownMessage}</TextBlock>
</border>

<style>
  .error {
    color: var(--system-fill-color-critical);
    text-wrap: wrap;
    -winui-based-on: CaptionTextBlockStyle;
  }

  /* Waiting for a first refusal: no room taken, and the card's gap above it is cancelled. */
  .error-line {
    height: 0;
    margin-top: -8px;
    opacity: 0;
  }

  .error-line-open {
    height: auto;
    margin-top: 0;
    opacity: 1;
    animation: error-in 250ms ease-out backwards;
  }

  .error-line-closed {
    animation: error-out 250ms ease-in forwards;
  }

  /* A refusal is one line of caption text. */
  @keyframes error-in {
    from {
      height: 0;
      opacity: 0;
    }

    to {
      height: 18px;
      opacity: 1;
    }
  }

  @keyframes error-out {
    from {
      height: 18px;
      opacity: 1;
    }

    to {
      height: 0;
      opacity: 0;
    }
  }

  /* Windows' "Animation effects" switch is off. */
  @media (prefers-reduced-motion: reduce) {
    .error-line-open,
    .error-line-closed {
      animation-duration: 0ms;
    }
  }
</style>
