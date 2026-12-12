<script lang="ts">
  import "#src/window/style/badge.css";
  import { BADGE_TEXT } from "#src/window/theming/row/theme-row-vocabulary.ts";
  import { launchOf } from "./theme-launch.ts";
  import type { ThemeBadge, ThemeRow } from "#src/protocol.g.ts";
  import { Border, Button, FluentGlyph, FontIcon, MenuFlyout, MenuFlyoutItem, StackPanel, TextBlock } from "winui-svelte/components";
  import { clipboard } from "winui-svelte/data-transfer";

  interface Props {
    theme: ThemeRow;
    badge: ThemeBadge;
  }

  const { theme, badge }: Props = $props();

  const launch = $derived(
    launchOf({
      theme,
      badge
    })
  );
</script>

{#if launch !== null}
  <Button
    class="badge badge-button"
    automationId={launch.automationId}
    automationName={launch.automationName}
    onclick={launch.open}
  >
    {#snippet contextFlyout()}
      <MenuFlyout>
        <MenuFlyoutItem onclick={() => clipboard.writeText(theme.origin)}>
          {launch.copyText}
          {#snippet icon()}
            <FontIcon glyph={FluentGlyph.Copy} />
          {/snippet}
        </MenuFlyoutItem>
      </MenuFlyout>
    {/snippet}
    <StackPanel class="badge-launch">
      <TextBlock class="badge-text">{BADGE_TEXT[badge]}</TextBlock>
      <FontIcon class="badge-launch-icon" glyph={FluentGlyph.OpenInNewWindow} />
    </StackPanel>
  </Button>
{:else}
  <Border class="badge">
    <TextBlock class="badge-text">{BADGE_TEXT[badge]}</TextBlock>
  </Border>
{/if}

<style>
  /* The badge's own fill is a Style, which the template's hover animation only showed for a moment: the
     hover and press brushes go to the template's states instead. */
  .badge-button {
    &:hover {
      background-color: var(--control-fill-color-secondary);
    }

    &:active {
      background-color: var(--control-fill-color-tertiary);
    }
  }

  .badge-launch {
    flex-direction: row;
    gap: 4px;
  }

  .badge-launch-icon {
    align-self: center;
    color: var(--text-fill-color-secondary);
    font-size: 10px;
  }
</style>
