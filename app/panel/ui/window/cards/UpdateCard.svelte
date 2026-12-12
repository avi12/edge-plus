<script lang="ts">
  import "#src/window/style/accent-button.css";
  import CardDescription from "./CardDescription.svelte";
  import CardFrame from "./CardFrame.svelte";
  import CardTitle from "./CardTitle.svelte";
  import type { UpdateView } from "#src/protocol.g.ts";
  import { usePanel } from "#src/window/host/panel.svelte.ts";
  import { Button, FluentGlyph } from "winui-svelte/components";

  interface Props {
    update: UpdateView;
  }

  const { update }: Props = $props();
  const panel = usePanel();

  let isRestarting = $state(false);

  async function restart() {
    isRestarting = true;
    const error = await panel.run({ kind: "restartToUpdate" });
    const isRefused = error !== null;
    if (isRefused) {
      isRestarting = false;
      panel.report(error);
    }
  }
</script>

<CardFrame glyph={FluentGlyph.Accept}>
  <CardTitle>Edge+ {update.version} is ready</CardTitle>
  <CardDescription>
    Restart Edge+ to finish updating. Edge keeps running, and your splits and themes stay as they are.
  </CardDescription>
  {#snippet end()}
    <Button class="accent-button" automationId="restart-to-update" isEnabled={!isRestarting} onclick={restart}>
      {#if isRestarting}
        Restarting
      {:else}
        Restart to update
      {/if}
    </Button>
  {/snippet}
</CardFrame>
