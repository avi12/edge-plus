<script lang="ts">
  import type { View } from "#src/protocol.g.ts";
  import { usePanel } from "#src/window/host/panel.svelte.ts";
  import "#src/window/style/visibility.css";
  import { createHeldText, Presence } from "#src/window/style/presence.svelte.ts";
  import { invisibleWhen } from "#src/window/style/visibility.ts";
  import { pausedNotice } from "#src/window/wording/shared-wording.ts";
  import { InfoBar, TextBlock } from "winui-svelte/components";

  interface Props {
    view: View;
  }

  const NOTICE_CLASSES = {
    [Presence.IDLE]: "action-notice",
    [Presence.OPEN]: "action-notice action-notice-open",
    [Presence.CLOSED]: "action-notice action-notice-closed"
  };

  const { view }: Props = $props();
  const panel = usePanel();

  const buildNotice = $derived(pausedNotice(view));

  // The last notice stays in the bar while it slides away, after the panel has cleared it.
  const notice = createHeldText(() => panel.actionNotice);
  const noticeClass = $derived(NOTICE_CLASSES[notice.name]);
</script>

<TextBlock class="open-edge-hint {invisibleWhen(view.isEdgeRunning)}">
  Open Edge to apply changes.
</TextBlock>
<InfoBar isClosable={false} isOpen={buildNotice.length > 0} message={buildNotice} severity="Warning" />
<border class={noticeClass}>
  <!-- The bar never closes itself: the click only clears the notice, and the class slides it away. -->
  <InfoBar
    isClosable
    isOpen
    message={notice.text}
    onclosing={(_sender, args) => {
      args.cancel = true;
      panel.actionNotice = "";
    }}
    severity="Error"
  />
</border>

<style>
  .open-edge-hint {
    margin-right: 4px;
    margin-bottom: 4px;
    margin-left: 4px;
    color: var(--text-fill-color-secondary);
    -winui-based-on: CaptionTextBlockStyle;
  }

  /* Waiting for a first notice: no room taken. */
  .action-notice {
    height: 0;
    opacity: 0;
  }

  .action-notice-open {
    height: auto;
    opacity: 1;
    animation: notice-in 250ms ease-out backwards;
  }

  .action-notice-closed {
    animation: notice-out 250ms ease-in forwards;
  }

  /* An error notice is one or two lines beside its icon and close button. */
  @keyframes notice-in {
    from {
      height: 0;
      opacity: 0;
    }

    to {
      height: 64px;
      opacity: 1;
    }
  }

  @keyframes notice-out {
    from {
      height: 64px;
      opacity: 1;
    }

    to {
      height: 0;
      opacity: 0;
    }
  }

  /* Windows' "Animation effects" switch is off. */
  @media (prefers-reduced-motion: reduce) {
    .action-notice-open,
    .action-notice-closed {
      animation-duration: 0ms;
    }
  }
</style>
