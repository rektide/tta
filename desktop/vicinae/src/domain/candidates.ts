import type {
  InventorySnapshot,
  ProjectEntry,
  SessionEntry,
  WindowEntry,
} from "./types.ts";

export function parseCandidateLines(stdout: string): string[] {
  if (!stdout) {
    return [];
  }
  const seen = new Set<string>();
  const results: string[] = [];
  for (const rawLine of stdout.split("\n")) {
    const line = rawLine.endsWith("\r") ? rawLine.slice(0, -1) : rawLine;
    if (line.length === 0 || seen.has(line)) {
      continue;
    }
    seen.add(line);
    results.push(line);
  }
  return results;
}

export function parseDiagnostics(stderr: string): string[] {
  if (!stderr) {
    return [];
  }
  return stderr
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line.length > 0);
}

export function parseSessionEntries(stdout: string): SessionEntry[] {
  return parseCandidateLines(stdout).map((selector) => ({
    kind: "session",
    selector,
    attached: 0,
    isAttached: false,
    windows: 0,
    viewCount: 1,
  }));
}

export function parseProjectSelector(selector: string, path?: string): ProjectEntry {
  const match = /^@(\d+)\/(.+)$/.exec(selector);
  if (match) {
    return {
      kind: "project",
      selector,
      rootSlot: Number(match[1]),
      displayName: match[2],
      path,
    };
  }
  return {
    kind: "project",
    selector,
    displayName: selector,
    path,
  };
}

export function parseProjectEntries(stdout: string): ProjectEntry[] {
  return parseCandidateLines(stdout).map((selector) => parseProjectSelector(selector));
}

export function extractShortTitle(title: string): string {
  const separatorIndex = title.indexOf(" - ");
  if (separatorIndex === -1) {
    return title;
  }
  return title.slice(0, separatorIndex);
}

type RawInventoryJson = {
  readonly schema_version?: number;
  readonly now?: number;
  readonly windows?: ReadonlyArray<{
    readonly backend: string;
    readonly socket?: string;
    readonly id?: string;
    readonly title: string;
    readonly short_title?: string;
    readonly app_id?: string;
    readonly active?: boolean;
  }>;
  readonly workspaces?: ReadonlyArray<{
    readonly selector: string;
    readonly group?: string;
    readonly attached?: number;
    readonly is_attached?: boolean;
    readonly windows?: number;
    readonly created?: number;
    readonly activity?: number;
    readonly last_attached?: number;
    readonly views?: ReadonlyArray<unknown>;
  }>;
  readonly projects?: ReadonlyArray<{
    readonly selector: string;
    readonly name: string;
    readonly root_slot?: number;
    readonly path?: string;
  }>;
  readonly health?: {
    readonly windows?: { readonly ok?: boolean; readonly backend?: string; readonly error?: string };
    readonly sessions?: { readonly ok?: boolean; readonly error?: string };
    readonly projects?: { readonly ok?: boolean; readonly error?: string };
    readonly warnings?: readonly string[];
  };
};

export function parseInventoryJson(stdout: string): InventorySnapshot {
  const raw = JSON.parse(stdout) as RawInventoryJson;
  const now = typeof raw.now === "number" ? raw.now : Math.floor(Date.now() / 1000);

  const windows: WindowEntry[] = (raw.windows ?? [])
    .filter((win) => (win.app_id ?? "").toLowerCase() !== "vicinae")
    .map((win, index) => ({
      kind: "window",
      key: `tta:${win.backend}:${win.id ?? index}`,
      source: "tta",
      backend: win.backend,
      socket: win.socket,
      id: win.id,
      title: win.title,
      shortTitle: win.short_title ?? extractShortTitle(win.title),
      appId: win.app_id,
      active: Boolean(win.active),
    }));

  const sessions: SessionEntry[] = (raw.workspaces ?? []).map((ws) => ({
    kind: "session",
    selector: ws.selector,
    group: ws.group,
    attached: ws.attached ?? 0,
    isAttached: Boolean(ws.is_attached ?? (ws.attached ?? 0) > 0),
    windows: ws.windows ?? 0,
    created: ws.created,
    activity: ws.activity,
    lastAttached: ws.last_attached,
    viewCount: ws.views?.length ?? 1,
  }));

  const projects: ProjectEntry[] = (raw.projects ?? []).map((proj) => ({
    kind: "project",
    selector: proj.selector,
    displayName: proj.name,
    rootSlot: proj.root_slot,
    path: proj.path,
  }));

  const warnings = raw.health?.warnings ?? [];

  return {
    now,
    windows,
    sessions,
    projects,
    health: {
      windows: {
        ok: raw.health?.windows?.ok ?? true,
        backend: raw.health?.windows?.backend,
        error: raw.health?.windows?.error,
        warnings: [],
      },
      sessions: {
        ok: raw.health?.sessions?.ok ?? true,
        error: raw.health?.sessions?.error,
        warnings: [],
      },
      projects: {
        ok: raw.health?.projects?.ok ?? true,
        error: raw.health?.projects?.error,
        warnings,
      },
    },
  };
}
