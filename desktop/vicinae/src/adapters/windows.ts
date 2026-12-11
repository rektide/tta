import { WindowManagement } from "@vicinae/api";

import { extractShortTitle } from "../domain/candidates.ts";
import type { SourceHealth, WindowEntry } from "../domain/types.ts";

function isVicinaeSelfWindow(win: WindowManagement.Window): boolean {
  const appId = win.application?.id?.toLowerCase() ?? "";
  const appName = win.application?.name?.toLowerCase() ?? "";
  return appId === "vicinae" || appName === "vicinae";
}

export async function queryVicinaeWindows(): Promise<{
  readonly windows: readonly WindowEntry[];
  readonly handles: ReadonlyMap<string, WindowManagement.Window>;
  readonly health: SourceHealth;
}> {
  try {
    const rawWindows = await WindowManagement.getWindows();
    const handles = new Map<string, WindowManagement.Window>();
    const windows: WindowEntry[] = [];

    for (const win of rawWindows) {
      if (isVicinaeSelfWindow(win)) {
        continue;
      }
      const key = `vicinae:${win.id}`;
      handles.set(key, win);
      windows.push({
        kind: "window",
        key,
        source: "vicinae",
        id: win.id,
        title: win.title,
        shortTitle: extractShortTitle(win.title),
        appName: win.application?.name,
        appId: win.application?.id,
        workspaceId: win.workspaceId,
        active: win.active,
      });
    }

    return {
      windows,
      handles,
      health: { ok: true, backend: "vicinae", warnings: [] },
    };
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    return {
      windows: [],
      handles: new Map(),
      health: { ok: false, error: message, warnings: [] },
    };
  }
}
