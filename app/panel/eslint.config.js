import { svelte } from "lint-config/eslint/svelte";

export default svelte({ ignores: ["dist/", "src-tauri/", ".winapp/", "ui/protocol.g.ts", ".claude/worktrees/"] });
