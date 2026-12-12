import { launchUri, revealInExplorer } from "winui-svelte/data-transfer";

import type { ThemeBadge, ThemeRow } from "#src/protocol.g.ts";
import { ThemeBadgeName } from "#src/window/theming/theme-vocabulary.ts";

/** A Local or Store badge opens where the theme came from; null for the others. */
export function launchOf({ theme, badge }: { theme: ThemeRow; badge: ThemeBadge }) {
  const hasOrigin = theme.origin.length > 0;
  if (!hasOrigin) {
    return null;
  }

  if (badge === ThemeBadgeName.local) {
    return {
      automationId: `reveal-${theme.id}`,
      automationName: `Show ${theme.name} in File Explorer`,
      copyText: "Copy file path",
      open: () => revealInExplorer(theme.origin)
    };
  }

  if (badge === ThemeBadgeName.store) {
    return {
      automationId: `launch-${theme.id}`,
      automationName: `Open ${theme.name} in the browser`,
      copyText: "Copy link",
      open: () => launchUri(theme.origin)
    };
  }

  return null;
}
