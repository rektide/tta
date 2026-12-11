export type TtaContext = {
  readonly ttaBin: string;
  readonly roots: readonly string[];
  readonly socketName?: string;
  readonly socketPath?: string;
  readonly terminalProgram?: string;
};

export type WindowEntry = {
  readonly kind: "window";
  readonly key: string;
  readonly source: "tta" | "vicinae";
  readonly backend?: string;
  readonly socket?: string;
  readonly id?: string;
  readonly title: string;
  readonly shortTitle: string;
  readonly appName?: string;
  readonly appId?: string;
  readonly workspaceId?: string;
  readonly active: boolean;
};

export type SessionEntry = {
  readonly kind: "session";
  readonly selector: string;
  readonly group?: string;
  readonly attached: number;
  readonly isAttached: boolean;
  readonly windows: number;
  readonly created?: number;
  readonly activity?: number;
  readonly lastAttached?: number;
  readonly viewCount: number;
};

export type ProjectEntry = {
  readonly kind: "project";
  readonly selector: string;
  readonly displayName: string;
  readonly rootSlot?: number;
  readonly path?: string;
};

export type SourceHealth = {
  readonly ok: boolean;
  readonly backend?: string;
  readonly error?: string;
  readonly warnings: readonly string[];
};

export type InventorySnapshot = {
  readonly now: number;
  readonly windows: readonly WindowEntry[];
  readonly sessions: readonly SessionEntry[];
  readonly projects: readonly ProjectEntry[];
  readonly health: {
    readonly windows: SourceHealth;
    readonly sessions: SourceHealth;
    readonly projects: SourceHealth;
  };
};

export type CategoryFilter = "all" | "windows" | "sessions" | "projects";
