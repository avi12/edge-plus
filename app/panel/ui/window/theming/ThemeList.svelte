<script lang="ts">
  import { type KeyEventArguments, keyEventOf, type KeyHandlerSender } from "./reorder/key-arguments.ts";
  import { movedIds } from "./reorder/reorder-math.ts";
  import { ThemeReorder } from "./reorder/theme-reorder.svelte.ts";
  import { ThemeBadgeName } from "./theme-vocabulary.ts";
  import ThemeRow from "./row/ThemeRow.svelte";
  import type { ColorMode, ThemeRow as Row } from "#src/protocol.g.ts";
  import CardDescription from "#src/window/cards/CardDescription.svelte";
  import "../style/visibility.css";
  import { Presence, presenceOf } from "#src/window/style/presence.ts";
  import { invisibleWhen } from "#src/window/style/visibility.ts";
  import { untrack } from "svelte";
  import { flip } from "svelte/animate";
  import { SvelteSet } from "svelte/reactivity";
  import { StackPanel } from "winui-svelte/components";
  import { VirtualKey } from "winui-svelte/enums";
  import { modifierKeysHeld } from "winui-svelte/input";

  interface Props {
    rows: Row[];
    /** Edge's default theme, the fixed first row; its id is empty. */
    defaultTheme: Row;
    /** A theme is being added to be used at once (Shift): the row that appears for it waits for Edge to wear it. */
    isUsingNewTheme: boolean;
    onremove: (id: string) => void;
    onremoveedge: (id: string) => void;
    onreorder: (ids: string[]) => void;
    onassign: (choice: {
      mode: ColorMode;
      id: string;
    }) => void;
  }

  const { rows, defaultTheme, isUsingNewTheme, onremove, onremoveedge, onreorder, onassign }: Props = $props();
  const EMPTY_LINE_CLASSES = {
    [Presence.IDLE]: "empty-line",
    [Presence.OPEN]: "empty-line empty-line-open",
    [Presence.CLOSED]: "empty-line empty-line-closed"
  };
  const MIN_REORDERABLE_THEMES = 2;
  /** The glide of a row to its new place when a key moved it. */
  const KEY_MOVE_MILLISECONDS = 200;
  const canReorder = $derived(rows.length >= MIN_REORDERABLE_THEMES);
  const hasThemes = $derived(rows.length > 0);
  // Resting hidden before the list has been empty, then open or closed.
  let hasBeenEmpty = $state(false);
  $effect(() => {
    if (!hasThemes) {
      hasBeenEmpty = true;
    }
  });
  const emptyLineClass = $derived(
    EMPTY_LINE_CLASSES[presenceOf({
      isOpen: !hasThemes,
      hasBeenOpen: hasBeenEmpty 
    })]
  );
  // The order the user just made, shown until the core's view agrees: the
  // rows stand in it at once instead of snapping back for the round trip.
  let madeOrder = $state<string[] | null>(null);
  const shown = $derived.by(() => {
    if (madeOrder === null) {
      return rows;
    }

    const byId = new Map(rows.map(row => [row.id, row]));
    const inMadeOrder = madeOrder.flatMap(id => byId.get(id) ?? []);
    const added = rows.filter(row => !madeOrder?.includes(row.id));
    return [...inMadeOrder, ...added];
  });

  $effect(() => {
    const isSameSize = madeOrder?.length === rows.length;
    const isAgreed = isSameSize && madeOrder?.every((id, iRow) => rows[iRow]?.id === id);
    if (isAgreed) {
      madeOrder = null;
    }
  });

  function commit(ids: string[]) {
    madeOrder = ids;
    onreorder(ids);
  }

  // The rows that were there before this render: one that is not among them has just been added.
  const knownIds = new SvelteSet(untrack(() => rows.map(row => row.id)));
  $effect(() => {
    knownIds.clear();
    for (const row of shown) {
      knownIds.add(row.id);
    }
  });

  const reorder = new ThemeReorder({
    orderOf: () => shown.map(row => row.id),
    onCommit: commit
  });

  /** How far Alt with each arrow key moves a row. */
  const KEY_STEPS = new Map<number, number>([
    [VirtualKey.Up, -1],
    [VirtualKey.Down, 1]
  ]);

  function moveByKey({ args, id }: {
    args: KeyEventArguments;
    id: string;
  }) {
    const keyEvent = keyEventOf(args);
    const step = KEY_STEPS.get(keyEvent.key);
    const isMoveKey = step !== undefined && modifierKeysHeld().altKey;
    if (!isMoveKey) {
      return;
    }

    keyEvent.handled = true;
    const ids = shown.map(row => row.id);
    const index = ids.indexOf(id);
    const target = index + step;
    const isInside = target >= 0 && target < ids.length;
    if (isInside) {
      commit(
        movedIds({
          ids,
          index,
          target
        })
      );
    }
  }

  function isEdgeOnly(row: Row) {
    const isPanelOwned = row.badges.includes(ThemeBadgeName.local) || row.badges.includes(ThemeBadgeName.store);
    return !isPanelOwned && row.badges.includes(ThemeBadgeName.installedInEdge);
  }

  function glideMilliseconds() {
    if (reorder.isCommitting) {
      return 0;
    }

    return KEY_MOVE_MILLISECONDS;
  }
</script>

<StackPanel>
  <ThemeRow
    {canReorder}
    isFixed
    onassign={mode => onassign({
      mode,
      id: defaultTheme.id
    })}
    onremove={null}
    theme={defaultTheme}
  />
  <StackPanel
    class="themes {invisibleWhen(!hasThemes)}"
    automationHelpText="Drag a theme, or press Alt+Up or Alt+Down, to move it in this list."
    automationName="Themes"
  >
    {#each shown as row (row.id)}
      {@const isEdge = isEdgeOnly(row)}
      {@const handlers = canReorder ? reorder.handlers(row.id) : undefined}
      <border
        class="theme-list-item"
        class:lifted={reorder.draggedId === row.id}
        {@attach reorder.row(row.id)}
        onpointercanceled={handlers?.onpointercanceled}
        onpointermoved={handlers?.onpointermoved}
        onpointerpressed={handlers?.onpointerpressed}
        onpointerreleased={handlers?.onpointerreleased}
        onpreviewkeydown={(_sender: KeyHandlerSender, args: KeyEventArguments) => moveByKey({
          args,
          id: row.id
        })}
        animate:flip={{ duration: glideMilliseconds }}
      >
        <ThemeRow
          {canReorder}
          isNew={!knownIds.has(row.id)}
          isUsedNow={isUsingNewTheme}
          onassign={mode => onassign({
            mode,
            id: row.id
          })}
          onremove={() => (isEdge ? onremoveedge(row.id) : onremove(row.id))}
          shouldConfirmRemove={isEdge}
          theme={row}
        />
      </border>
    {/each}
  </StackPanel>
  <!-- Outside the rows' panel and always mounted: WinUI holds an added child back until its deletes and moves
       finish, so a line added late showed up late; a class slides this one open and shut. -->
  <border class={emptyLineClass}>
    <CardDescription>No themes yet - paste a store link or add a local theme (.crx, .zip or folder).</CardDescription>
  </border>
</StackPanel>

<style>
  .theme-list-item {
    min-height: 36px;
    padding: 0;
    background: transparent;
  }

  /* Opaque and above the others while it is dragged: the rows it passes slide under it. */
  .lifted {
    z-index: 1;
    background: var(--card-background-fill-color-default);
    -winui-elevation: 24px;
  }

  /* Waiting for the list to be empty: no room taken. WinUI's fast motion duration. */
  .empty-line {
    overflow: hidden;
    height: 0;
    opacity: 0;
  }

  .empty-line-open {
    height: auto;
    opacity: 1;
    animation: empty-line-in 167ms ease-out backwards;
  }

  .empty-line-closed {
    animation: empty-line-out 167ms ease-in forwards;
  }

  /* The line wraps to two lines in the card. */
  @keyframes empty-line-in {
    from {
      height: 0;
      opacity: 0;
    }

    to {
      height: 36px;
      opacity: 1;
    }
  }

  @keyframes empty-line-out {
    from {
      height: 36px;
      opacity: 1;
    }

    to {
      height: 0;
      opacity: 0;
    }
  }

  /* Windows' "Animation effects" switch is off. */
  @media (prefers-reduced-motion: reduce) {
    .empty-line-open,
    .empty-line-closed {
      animation-duration: 0ms;
    }
  }
</style>
