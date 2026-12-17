<script lang="ts">
  import type { Panel } from "./host/panel.svelte.ts";
  import PanelPage from "./page/PanelPage.svelte";
  import type { Bounds, View } from "#src/protocol.g.ts";
  import { pathToFileURL } from "node:url";
  import { registerControls } from "winui-svelte";
  import { Border } from "winui-svelte/bindings/microsoft/ui/xaml/controls/Border";
  import { Grid, Image, TextBlock, Window } from "winui-svelte/components";
  import type { WindowTheme } from "winui-svelte/enums";

  // Plain <border> elements (where a class: directive, an attachment or pointer
  // events need the element itself) name the control directly: register it before
  // anything renders, instead of relying on a <Border> component having run first.
  // A minified release renders the notices before any card, so it crashed there.
  registerControls({ Border });

  interface Props {
    view: View;
    panel: Panel;
    placement: Bounds | null;
    isBackground: boolean;
    theme: WindowTheme;
    refresh: () => void;
    reportBounds: (bounds: Bounds) => void;
    onclosed: () => void;
  }

  const {
    view,
    panel,
    placement,
    isBackground,
    theme,
    refresh,
    reportBounds,
    onclosed
  }: Props = $props();

  const WINDOW_WIDTH = 560;
  const WINDOW_HEIGHT = 640;
  const MINIMUM_HEIGHT = 420;
</script>

<Window
  appUserModelId={view.appUserModelId}
  backdrop="acrylic"
  height={WINDOW_HEIGHT}
  icon={view.icon}
  isMaximizable={false}
  isParked={isBackground}
  maxWidth={WINDOW_WIDTH}
  minHeight={MINIMUM_HEIGHT}
  minWidth={WINDOW_WIDTH}
  onactivechanged={isActive => isActive && refresh()}
  onboundschanged={reportBounds}
  {onclosed}
  placement={placement && {
    x: placement.x,
    y: placement.y,
    height: placement.height
  }}
  {theme}
  title={view.productName}
  width={WINDOW_WIDTH}
  bind:handle={panel.window}
>
  {#snippet titleBar()}
    <Grid class="title-bar">
      <Image class="title-icon" source={pathToFileURL(view.icon).href} />
      <TextBlock class="title-name">{view.productName}</TextBlock>
      <TextBlock class="title-status" class:shown={panel.isStatusShown}>{panel.statusLine}</TextBlock>
    </Grid>
  {/snippet}
  <PanelPage {panel} {view} />
</Window>

<style>
  .title-bar {
    grid-template-columns: auto auto 1fr;
    height: 40px;
    padding-left: 14px;
  }

  .title-icon {
    align-self: center;
    width: 16px;
    height: 16px;
  }

  .title-name {
    grid-column: 2;
    align-self: center;
    margin-left: 10px;
    -winui-based-on: CaptionTextBlockStyle;
  }

  .title-status {
    grid-column: 3;
    align-self: center;
    margin-left: 12px;
    color: var(--text-fill-color-secondary);
    opacity: 0;
    transition: opacity 120ms;
    -winui-based-on: CaptionTextBlockStyle;
  }

  .title-status.shown {
    opacity: 1;
  }
</style>
