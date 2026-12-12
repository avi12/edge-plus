<script lang="ts">
  import type { ThemeRow } from "#src/protocol.g.ts";
  import { Button, StackPanel, TextBlock } from "winui-svelte/components";

  interface Props {
    theme: ThemeRow;
    isInUse: boolean;
    onconfirm: () => void;
    oncancel: () => void;
  }

  const { theme, isInUse, onconfirm, oncancel }: Props = $props();
</script>

<StackPanel class="confirm">
  <TextBlock class="confirm-title">Remove {theme.name} from Edge?</TextBlock>
  <TextBlock class="confirm-detail">
    {#if isInUse}
      This uninstalls the theme from your Edge profile, and Edge goes back to its default theme.
    {:else}
      This uninstalls the theme from your Edge profile.
    {/if}
  </TextBlock>
  <StackPanel class="confirm-buttons">
    <Button automationId="confirm-remove-{theme.id}" onclick={onconfirm}>Remove</Button>
    <Button automationId="cancel-remove-{theme.id}" onclick={oncancel}>Cancel</Button>
  </StackPanel>
</StackPanel>

<style>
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
