import type { WindowManagement } from "@vicinae/api";

import type { InventorySnapshot, TtaContext } from "../domain/types.ts";
import { queryTtaInventory, resolveTtaBinary, runTtaAction } from "./tta.ts";
import { queryVicinaeWindows } from "./windows.ts";

export { resolveTtaBinary, runTtaAction };

export type LoadedInventory = {
  readonly snapshot: InventorySnapshot;
  readonly vicinaeWindowHandles: ReadonlyMap<string, WindowManagement.Window>;
  readonly usedLegacyFallback: boolean;
};

export async function loadInventory(
  context: TtaContext,
  options: { readonly showWindows: boolean; readonly signal: AbortSignal },
): Promise<LoadedInventory> {
  const { snapshot, usedLegacyFallback } = await queryTtaInventory(context, options);

  // Rust tta's winstate backend owns desktop windows when available; fall back
  // to Vicinae's WindowManagement only if winstate could not list windows.
  if (options.showWindows && !snapshot.health.windows.ok) {
    const fallback = await queryVicinaeWindows();
    if (fallback.health.ok) {
      return {
        snapshot: {
          ...snapshot,
          windows: fallback.windows,
          health: {
            ...snapshot.health,
            windows: fallback.health,
          },
        },
        vicinaeWindowHandles: fallback.handles,
        usedLegacyFallback,
      };
    }
  }

  return {
    snapshot,
    vicinaeWindowHandles: new Map(),
    usedLegacyFallback,
  };
}
