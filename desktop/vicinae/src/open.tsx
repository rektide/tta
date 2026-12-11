import os from "node:os";
import { useCallback, useEffect, useMemo, useRef, useState, type JSX } from "react";
import {
  Action,
  ActionPanel,
  Color,
  Icon,
  type Keyboard,
  List,
  Toast,
  closeMainWindow,
  getPreferenceValues,
  runInTerminal,
  showToast,
  type WindowManagement,
} from "@vicinae/api";

import { loadInventory, resolveTtaBinary, runTtaAction } from "./adapters/inventory.ts";
import {
  abbreviateHome,
  buildLaunchArgv,
  buildWindowFocusArgv,
  formatRelativeTime,
  formatShellCommand,
  looksLikePath,
  parseRootsPreference,
  prepareDirectSelector,
  type LaunchOptions,
} from "./domain/args.ts";
import { filterInventory } from "./domain/filter.ts";
import type {
  CategoryFilter,
  InventorySnapshot,
  ProjectEntry,
  SessionEntry,
  TtaContext,
  WindowEntry,
} from "./domain/types.ts";

type CommandPreferences = {
  readonly ttaPath?: string;
  readonly roots?: string;
  readonly socketName?: string;
  readonly socketPath?: string;
  readonly showWindows?: boolean;
  readonly terminalProgram?: string;
};

const SHORTCUT_COPY: Keyboard.Shortcut.Common = "copy";
const SHORTCUT_COPY_COMMAND: Keyboard.Shortcut = { modifiers: ["cmd", "shift"], key: "c" };
const SHORTCUT_REFRESH: Keyboard.Shortcut.Common = "refresh";

const EMPTY_SNAPSHOT: InventorySnapshot = {
  now: 0,
  windows: [],
  sessions: [],
  projects: [],
  health: {
    windows: { ok: true, warnings: [] },
    sessions: { ok: true, warnings: [] },
    projects: { ok: true, warnings: [] },
  },
};

export default function OpenWorkspaceCommand(): JSX.Element {
  const preferences = getPreferenceValues<CommandPreferences>();
  const homeDir = useMemo(() => os.homedir(), []);

  const context: TtaContext = useMemo(
    () => ({
      ttaBin: resolveTtaBinary(preferences.ttaPath),
      roots: parseRootsPreference(preferences.roots, homeDir),
      socketName: preferences.socketName?.trim() || undefined,
      socketPath: preferences.socketPath?.trim() || undefined,
      terminalProgram: preferences.terminalProgram?.trim() || undefined,
    }),
    [
      preferences.ttaPath,
      preferences.roots,
      preferences.socketName,
      preferences.socketPath,
      preferences.terminalProgram,
      homeDir,
    ],
  );

  const showWindows = preferences.showWindows ?? true;

  const [query, setQuery] = useState("");
  const [category, setCategory] = useState<CategoryFilter>("all");
  const [loading, setLoading] = useState(true);
  const [snapshot, setSnapshot] = useState<InventorySnapshot>(EMPTY_SNAPSHOT);
  const [usedLegacyFallback, setUsedLegacyFallback] = useState(false);
  const [refreshTick, setRefreshTick] = useState(0);

  const vicinaeHandlesRef = useRef<ReadonlyMap<string, WindowManagement.Window>>(new Map());

  const triggerRefresh = useCallback(() => {
    setRefreshTick((tick) => tick + 1);
  }, []);

  useEffect(() => {
    const controller = new AbortController();

    async function load(): Promise<void> {
      setLoading(true);
      try {
        const result = await loadInventory(context, {
          showWindows,
          signal: controller.signal,
        });
        if (controller.signal.aborted) {
          return;
        }
        vicinaeHandlesRef.current = result.vicinaeWindowHandles;
        setSnapshot(result.snapshot);
        setUsedLegacyFallback(result.usedLegacyFallback);

        const failedSources = collectSourceFailures(result.snapshot);
        if (failedSources.length > 0) {
          await showToast({
            style: Toast.Style.Failure,
            title: "Some TTA sources failed",
            message: failedSources.join(" · "),
          });
        }
      } catch (error) {
        if (controller.signal.aborted) {
          return;
        }
        const message = error instanceof Error ? error.message : String(error);
        await showToast({
          style: Toast.Style.Failure,
          title: "Failed to query TTA",
          message,
        });
      } finally {
        if (!controller.signal.aborted) {
          setLoading(false);
        }
      }
    }

    void load();

    return () => {
      controller.abort();
    };
  }, [context, showWindows, refreshTick]);

  const filtered = useMemo(
    () => filterInventory(snapshot, query, category),
    [snapshot, query, category],
  );

  const launchTta = useCallback(
    async (selector: string, options: LaunchOptions = {}, titleHint?: string) => {
      try {
        if (usedLegacyFallback) {
          const argv = buildLaunchArgv(context, selector, {
            ...options,
            newTerminal: false,
          });
          await runInTerminal(argv, { title: titleHint });
        } else {
          // Rust tta handles desktop window focus first and spawns the user's
          // default terminal running tta inside $SHELL when tmux entry is needed.
          const argv = buildLaunchArgv(context, selector, {
            ...options,
            newTerminal: true,
          });
          await runTtaAction(argv);
        }
        await closeMainWindow();
      } catch (error) {
        const message = error instanceof Error ? error.message : String(error);
        await showToast({
          style: Toast.Style.Failure,
          title: `Failed to run tta for ${selector}`,
          message,
        });
      }
    },
    [context, usedLegacyFallback],
  );

  const focusWindow = useCallback(
    async (win: WindowEntry) => {
      try {
        if (win.source === "tta" && win.backend && win.socket && win.id) {
          await runTtaAction(
            buildWindowFocusArgv(context.ttaBin, {
              backend: win.backend,
              socket: win.socket,
              id: win.id,
            }),
          );
          await closeMainWindow();
          return;
        }

        const handle = vicinaeHandlesRef.current.get(win.key);
        if (handle) {
          const focused = await handle.focus();
          if (!focused) {
            await showToast({
              style: Toast.Style.Failure,
              title: "Could not focus window",
              message: win.title,
            });
            return;
          }
          await closeMainWindow();
          return;
        }

        // Wayland/non-serializable backend fallback: let tta match & focus directly.
        await runTtaAction(buildLaunchArgv(context, win.shortTitle || win.title));
        await closeMainWindow();
      } catch (error) {
        const message = error instanceof Error ? error.message : String(error);
        await showToast({
          style: Toast.Style.Failure,
          title: "Window focus failed",
          message,
        });
      }
    },
    [context],
  );

  const trimmedQuery = query.trim();
  const totalMatches =
    filtered.windows.length + filtered.sessions.length + filtered.projects.length;
  const warnings = collectSourceWarnings(snapshot);
  const directSelector = trimmedQuery ? prepareDirectSelector(trimmedQuery, homeDir) : "";
  const queryIsPath = trimmedQuery.length > 0 && looksLikePath(trimmedQuery);

  return (
    <List
      isLoading={loading}
      filtering={false}
      onSearchTextChange={setQuery}
      searchBarPlaceholder="Focus window, attach tmux session, open project, or enter a path..."
      searchBarAccessory={
        <List.Dropdown
          tooltip="Filter source"
          value={category}
          onChange={(value) => setCategory(value as CategoryFilter)}
        >
          <List.Dropdown.Item title="All Sources" value="all" icon={Icon.Layers} />
          {showWindows ? (
            <List.Dropdown.Item title="Windows" value="windows" icon={Icon.AppWindow} />
          ) : null}
          <List.Dropdown.Item title="Tmux Sessions" value="sessions" icon={Icon.Terminal} />
          <List.Dropdown.Item title="Projects" value="projects" icon={Icon.Folder} />
        </List.Dropdown>
      }
    >
      {!loading && totalMatches === 0 && trimmedQuery.length === 0 ? (
        <List.EmptyView
          icon={Icon.MagnifyingGlass}
          title="No windows, sessions, or projects found"
          description={
            warnings.length > 0
              ? warnings.join(" · ")
              : `Using ${context.ttaBin}. Type a name or path to run tta directly.`
          }
          actions={
            <ActionPanel>
              <Action
                title="Refresh Sources"
                icon={Icon.ArrowClockwise}
                shortcut={SHORTCUT_REFRESH}
                onAction={triggerRefresh}
              />
            </ActionPanel>
          }
        />
      ) : null}

      {filtered.windows.length > 0 ? (
        <List.Section title="Windows" subtitle={String(filtered.windows.length)}>
          {filtered.windows.map((win) => (
            <WindowListItem
              key={win.key}
              entry={win}
              context={context}
              onFocus={focusWindow}
              onRunTta={launchTta}
              onRefresh={triggerRefresh}
            />
          ))}
        </List.Section>
      ) : null}

      {filtered.sessions.length > 0 ? (
        <List.Section title="Tmux Sessions" subtitle={String(filtered.sessions.length)}>
          {filtered.sessions.map((session) => (
            <SessionListItem
              key={`session:${session.selector}`}
              entry={session}
              now={snapshot.now}
              context={context}
              onRunTta={launchTta}
              onRefresh={triggerRefresh}
            />
          ))}
        </List.Section>
      ) : null}

      {filtered.projects.length > 0 ? (
        <List.Section title="Projects" subtitle={String(filtered.projects.length)}>
          {filtered.projects.map((project) => (
            <ProjectListItem
              key={`project:${project.selector}`}
              entry={project}
              homeDir={homeDir}
              context={context}
              onRunTta={launchTta}
              onRefresh={triggerRefresh}
            />
          ))}
        </List.Section>
      ) : null}

      {trimmedQuery.length > 0 ? (
        <List.Section title="Direct TTA">
          <List.Item
            key={`direct:${directSelector}`}
            title={queryIsPath ? `Open Path: ${trimmedQuery}` : `Run tta ${trimmedQuery}`}
            subtitle={
              queryIsPath
                ? directSelector !== trimmedQuery
                  ? directSelector
                  : "Enter directory directly in tmux"
                : "Focus matching window, or open terminal for tmux/project/default scaffold"
            }
            icon={queryIsPath ? Icon.Folder : Icon.Play}
            accessories={[{ tag: { value: queryIsPath ? "path" : "tta", color: Color.Blue } }]}
            actions={
              <ActionPanel>
                <Action
                  title={queryIsPath ? "Open Directory in Terminal" : "Run TTA"}
                  icon={Icon.Terminal}
                  onAction={() => {
                    void launchTta(
                      directSelector,
                      queryIsPath ? { focusWindow: false } : {},
                      trimmedQuery,
                    );
                  }}
                />
                {!queryIsPath ? (
                  <Action
                    title="Scaffold & Open New Project"
                    icon={Icon.Plus}
                    onAction={() => {
                      void launchTta(
                        trimmedQuery,
                        { focusWindow: false, scaffold: "default" },
                        trimmedQuery,
                      );
                    }}
                  />
                ) : null}
                <Action.CopyToClipboard
                  title="Copy TTA Command"
                  content={formatShellCommand(
                    buildLaunchArgv(
                      context,
                      directSelector,
                      queryIsPath ? { focusWindow: false } : {},
                    ),
                  )}
                  shortcut={SHORTCUT_COPY}
                />
                <ActionPanel.Section>
                  <Action
                    title="Refresh Sources"
                    icon={Icon.ArrowClockwise}
                    shortcut={SHORTCUT_REFRESH}
                    onAction={triggerRefresh}
                  />
                </ActionPanel.Section>
              </ActionPanel>
            }
          />
        </List.Section>
      ) : null}
    </List>
  );
}

function WindowListItem({
  entry,
  context,
  onFocus,
  onRunTta,
  onRefresh,
}: {
  readonly entry: WindowEntry;
  readonly context: TtaContext;
  readonly onFocus: (win: WindowEntry) => Promise<void>;
  readonly onRunTta: (selector: string, options?: LaunchOptions, title?: string) => Promise<void>;
  readonly onRefresh: () => void;
}): JSX.Element {
  const accessories: List.Item.Accessory[] = [];
  if (entry.active) {
    accessories.push({ tag: { value: "Active", color: Color.Green } });
  }
  if (entry.workspaceId) {
    accessories.push({ text: `ws ${entry.workspaceId}` });
  }

  const subtitleParts: string[] = [];
  if (entry.appName) {
    subtitleParts.push(entry.appName);
  } else if (entry.appId) {
    subtitleParts.push(entry.appId);
  }
  if (entry.shortTitle !== entry.title) {
    subtitleParts.push(entry.title);
  }

  return (
    <List.Item
      title={entry.shortTitle || entry.title || entry.appName || entry.appId || entry.key}
      subtitle={subtitleParts.join(" · ") || undefined}
      icon={Icon.AppWindow}
      accessories={accessories}
      actions={
        <ActionPanel>
          <Action
            title="Focus Window"
            icon={Icon.AppWindow}
            onAction={() => {
              void onFocus(entry);
            }}
          />
          <Action
            title="Open Matching Tmux Workspace"
            icon={Icon.Terminal}
            onAction={() => {
              void onRunTta(
                entry.shortTitle || entry.title,
                { focusWindow: false, scaffold: "false" },
                entry.shortTitle || entry.title,
              );
            }}
          />
          <Action.CopyToClipboard
            title="Copy Window Title"
            content={entry.title}
            shortcut={SHORTCUT_COPY}
          />
          <Action.CopyToClipboard
            title="Copy TTA Command"
            content={formatShellCommand(buildLaunchArgv(context, entry.shortTitle || entry.title))}
            shortcut={SHORTCUT_COPY_COMMAND}
          />
          <ActionPanel.Section>
            <Action
              title="Refresh Sources"
              icon={Icon.ArrowClockwise}
              shortcut={SHORTCUT_REFRESH}
              onAction={onRefresh}
            />
          </ActionPanel.Section>
        </ActionPanel>
      }
    />
  );
}

function SessionListItem({
  entry,
  now,
  context,
  onRunTta,
  onRefresh,
}: {
  readonly entry: SessionEntry;
  readonly now: number;
  readonly context: TtaContext;
  readonly onRunTta: (selector: string, options?: LaunchOptions, title?: string) => Promise<void>;
  readonly onRefresh: () => void;
}): JSX.Element {
  const defaultArgv = buildLaunchArgv(context, entry.selector, {
    focusWindow: false,
    scaffold: "false",
  });

  const activityRel = formatRelativeTime(entry.activity, now);
  const subtitleParts: string[] = [];
  if (entry.windows > 0) {
    subtitleParts.push(`${entry.windows}w`);
  }
  if (entry.viewCount > 1) {
    subtitleParts.push(`${entry.viewCount} views`);
  }

  const accessories: List.Item.Accessory[] = [];
  if (activityRel) {
    accessories.push({ text: activityRel });
  }
  if (entry.isAttached) {
    accessories.push({
      tag: {
        value: entry.attached > 1 ? `${entry.attached} attached` : "attached",
        color: Color.Green,
      },
    });
  } else {
    accessories.push({
      tag: { value: "^ detached", color: Color.SecondaryText },
    });
  }

  return (
    <List.Item
      title={entry.selector}
      subtitle={subtitleParts.join(" · ") || "tmux session"}
      icon={Icon.Terminal}
      accessories={accessories}
      actions={
        <ActionPanel>
          <Action
            title="Open Session in Terminal"
            icon={Icon.Terminal}
            onAction={() => {
              void onRunTta(
                entry.selector,
                { focusWindow: false, scaffold: "false" },
                entry.selector,
              );
            }}
          />
          <Action
            title="Run Default TTA (Focus Window First)"
            icon={Icon.Play}
            onAction={() => {
              void onRunTta(entry.selector, { scaffold: "false" }, entry.selector);
            }}
          />
          <Action
            title="Open Shared View (--group=false)"
            icon={Icon.Layers}
            onAction={() => {
              void onRunTta(
                entry.selector,
                { focusWindow: false, group: false, scaffold: "false" },
                entry.selector,
              );
            }}
          />
          <Action.CopyToClipboard
            title="Copy Selector"
            content={entry.selector}
            shortcut={SHORTCUT_COPY}
          />
          <Action.CopyToClipboard
            title="Copy TTA Command"
            content={formatShellCommand(defaultArgv)}
            shortcut={SHORTCUT_COPY_COMMAND}
          />
          <ActionPanel.Section>
            <Action
              title="Refresh Sources"
              icon={Icon.ArrowClockwise}
              shortcut={SHORTCUT_REFRESH}
              onAction={onRefresh}
            />
          </ActionPanel.Section>
        </ActionPanel>
      }
    />
  );
}

function ProjectListItem({
  entry,
  homeDir,
  context,
  onRunTta,
  onRefresh,
}: {
  readonly entry: ProjectEntry;
  readonly homeDir: string;
  readonly context: TtaContext;
  readonly onRunTta: (selector: string, options?: LaunchOptions, title?: string) => Promise<void>;
  readonly onRefresh: () => void;
}): JSX.Element {
  const defaultArgv = buildLaunchArgv(context, entry.selector, {
    focusWindow: false,
    scaffold: "false",
  });

  const accessories: List.Item.Accessory[] = [];
  if (entry.rootSlot !== undefined) {
    accessories.push({ tag: { value: `@${entry.rootSlot}`, color: Color.Orange } });
  }

  const subtitle = entry.path
    ? abbreviateHome(entry.path, homeDir)
    : entry.rootSlot !== undefined
      ? entry.selector
      : "project";

  return (
    <List.Item
      title={entry.displayName}
      subtitle={subtitle}
      icon={Icon.Folder}
      accessories={accessories}
      actions={
        <ActionPanel>
          <Action
            title="Open Project in Terminal"
            icon={Icon.Terminal}
            onAction={() => {
              void onRunTta(
                entry.selector,
                { focusWindow: false, scaffold: "false" },
                entry.displayName,
              );
            }}
          />
          <Action
            title="Run Default TTA (Focus Window First)"
            icon={Icon.Play}
            onAction={() => {
              void onRunTta(entry.selector, { scaffold: "false" }, entry.displayName);
            }}
          />
          <Action
            title="Open Shared View (--group=false)"
            icon={Icon.Layers}
            onAction={() => {
              void onRunTta(
                entry.selector,
                { focusWindow: false, group: false, scaffold: "false" },
                entry.displayName,
              );
            }}
          />
          <Action.CopyToClipboard
            title="Copy Selector"
            content={entry.selector}
            shortcut={SHORTCUT_COPY}
          />
          <Action.CopyToClipboard
            title="Copy TTA Command"
            content={formatShellCommand(defaultArgv)}
            shortcut={SHORTCUT_COPY_COMMAND}
          />
          <ActionPanel.Section>
            <Action
              title="Refresh Sources"
              icon={Icon.ArrowClockwise}
              shortcut={SHORTCUT_REFRESH}
              onAction={onRefresh}
            />
          </ActionPanel.Section>
        </ActionPanel>
      }
    />
  );
}

function collectSourceFailures(snapshot: InventorySnapshot): string[] {
  const failures: string[] = [];
  if (!snapshot.health.windows.ok && snapshot.health.windows.error) {
    failures.push(`windows: ${snapshot.health.windows.error}`);
  }
  if (!snapshot.health.sessions.ok && snapshot.health.sessions.error) {
    failures.push(`sessions: ${snapshot.health.sessions.error}`);
  }
  if (!snapshot.health.projects.ok && snapshot.health.projects.error) {
    failures.push(`projects: ${snapshot.health.projects.error}`);
  }
  return failures;
}

function collectSourceWarnings(snapshot: InventorySnapshot): string[] {
  return [
    ...snapshot.health.windows.warnings,
    ...snapshot.health.sessions.warnings,
    ...snapshot.health.projects.warnings,
  ];
}
