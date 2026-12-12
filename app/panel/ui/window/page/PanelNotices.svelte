<script lang="ts">
  import type { View } from "#src/protocol.g.ts";
  import { usePanel } from "#src/window/host/panel.svelte.ts";
  import "../style/visibility.css";
  import { invisibleWhen } from "#src/window/style/visibility.ts";
  import { pausedNotice } from "#src/window/wording/shared-wording.ts";
  import { BADGE_MILLISECONDS, slideLine } from "#src/window/theming/row/badges/badge-motion.ts";
  import { motionDuration } from "#src/window/style/motion.ts";
  import { InfoBar, TextBlock } from "winui-svelte/components";

  /** An error notice: one or two lines of text beside its icon and close button. */
  const NOTICE_HEIGHT = 64;
  
  interface Props {
    view: View;
  }

  const { view }: Props = $props();
  const panel = usePanel();

  const buildNotice = $derived(pausedNotice(view));
</script>

<TextBlock class="open-edge-hint {invisibleWhen(view.isEdgeRunning)}">
  Open Edge to apply changes.
</TextBlock>
<InfoBar isClosable={false} isOpen={buildNotice.length > 0} message={buildNotice} severity="Warning" />
{#if panel.actionNotice.length > 0}
  <border transition:slideLine={{ duration: motionDuration(BADGE_MILLISECONDS), minimumHeight: NOTICE_HEIGHT }}>
    <InfoBar
      isClosable
      isOpen
      message={panel.actionNotice}
      onclosed={() => {
        panel.actionNotice = "";
      }}
      severity="Error"
    />
  </border>
{/if}

<style>
  .open-edge-hint {
    margin-right: 4px;
    margin-bottom: 4px;
    margin-left: 4px;
    color: var(--text-fill-color-secondary);
    -winui-based-on: CaptionTextBlockStyle;
  }
</style>
