import { describe, it } from "node:test";
import assert from "node:assert/strict";

import {
  abbreviateHome,
  buildCandidateArgs,
  buildContextArgs,
  buildInventoryArgs,
  buildLaunchArgv,
  buildWindowFocusArgv,
  expandHome,
  formatRelativeTime,
  formatShellCommand,
  looksLikePath,
  parseRootsPreference,
  prepareDirectSelector,
} from "../src/domain/args.ts";
import {
  extractShortTitle,
  parseCandidateLines,
  parseDiagnostics,
  parseInventoryJson,
  parseProjectEntries,
  parseProjectSelector,
} from "../src/domain/candidates.ts";
import { filterInventory, scoreField } from "../src/domain/filter.ts";
import type { InventorySnapshot } from "../src/domain/types.ts";

describe("args domain", () => {
  it("expands and abbreviates home prefix without mangling other paths", () => {
    assert.equal(expandHome("~", "/home/alice"), "/home/alice");
    assert.equal(expandHome("~/src/tta", "/home/alice"), "/home/alice/src/tta");
    assert.equal(expandHome("/opt/code", "/home/alice"), "/opt/code");
    assert.equal(expandHome("~bob/code", "/home/alice"), "~bob/code");
    assert.equal(abbreviateHome("/home/alice/src/tta", "/home/alice"), "~/src/tta");
    assert.equal(abbreviateHome("/opt/code", "/home/alice"), "/opt/code");
  });

  it("parses ordered colon or newline separated roots", () => {
    assert.deepEqual(parseRootsPreference("~/src:/srv/work\n/tmp/extra", "/home/alice"), [
      "/home/alice/src",
      "/srv/work",
      "/tmp/extra",
    ]);
    assert.deepEqual(parseRootsPreference("", "/home/alice"), []);
  });

  it("builds context, inventory, window focus, and launch args", () => {
    const context = {
      roots: ["/first", "/second"],
      socketName: "work",
    };
    assert.deepEqual(buildContextArgs(context), [
      "--root",
      "/first",
      "--root",
      "/second",
      "--socket-name",
      "work",
    ]);
    assert.deepEqual(buildCandidateArgs(context, "projects"), [
      "--root",
      "/first",
      "--root",
      "/second",
      "--socket-name",
      "work",
      "--completion-candidates",
      "projects",
    ]);
    assert.deepEqual(buildInventoryArgs(context, { showWindows: false }), [
      "--root",
      "/first",
      "--root",
      "/second",
      "--socket-name",
      "work",
      "--focus-window=false",
      "--inventory=json",
    ]);
    assert.deepEqual(
      buildWindowFocusArgv("/usr/bin/tta", {
        backend: "umbriel",
        socket: "/run/user/1000/umbriel.sock",
        id: "win-42",
      }),
      [
        "/usr/bin/tta",
        "--focus-window-id",
        "umbriel",
        "--",
        "/run/user/1000/umbriel.sock",
        "win-42",
      ],
    );
  });

  it("keeps leading-hyphen and punctuation selectors literal after -- with --new-terminal", () => {
    const argv = buildLaunchArgv(
      {
        ttaBin: "/home/alice/.local/bin/tta",
        roots: ["/r one"],
        terminalProgram: "ghostty",
      },
      "--dash 'quoted' $(nope) 日本語",
      { newTerminal: true, focusWindow: false, scaffold: "false" },
    );
    assert.deepEqual(argv, [
      "/home/alice/.local/bin/tta",
      "--root",
      "/r one",
      "--new-terminal",
      "--terminal-program",
      "ghostty",
      "--focus-window=false",
      "--scaffold=false",
      "--",
      "--dash 'quoted' $(nope) 日本語",
    ]);
  });

  it("formats POSIX shell-safe copyable commands and relative times", () => {
    const formatted = formatShellCommand([
      "tta",
      "--focus-window=false",
      "--",
      "quote'project with spaces",
    ]);
    assert.equal(formatted, "tta --focus-window=false -- 'quote'\\''project with spaces'");

    const now = 1_700_000_000;
    assert.equal(formatRelativeTime(now - 20, now), "just now");
    assert.equal(formatRelativeTime(now - 180, now), "3m ago");
    assert.equal(formatRelativeTime(now - 7200, now), "2h ago");
    assert.equal(formatRelativeTime(now - 172_800, now), "2d ago");
    assert.equal(formatRelativeTime(undefined, now), "");
  });

  it("recognizes path selectors and expands leading ~/", () => {
    assert.equal(looksLikePath("~/ff"), true);
    assert.equal(looksLikePath("/tmp/proj"), true);
    assert.equal(looksLikePath("tta"), false);
    assert.equal(prepareDirectSelector("  ~/ff  ", "/home/alice"), "/home/alice/ff");
    assert.equal(prepareDirectSelector("  my-proj ", "/home/alice"), "my-proj");
  });
});

describe("candidates and JSON inventory domain", () => {
  it("preserves exact raw selector text including spaces and duplicates removal", () => {
    const parsed = parseCandidateLines("alpha\nspace project\n--dash\nalpha\n\n");
    assert.deepEqual(parsed, ["alpha", "space project", "--dash"]);
  });

  it("parses qualified @N/name project selectors without losing raw selector", () => {
    assert.deepEqual(parseProjectSelector("@2/shared", "/srv/shared"), {
      kind: "project",
      selector: "@2/shared",
      rootSlot: 2,
      displayName: "shared",
      path: "/srv/shared",
    });
    assert.deepEqual(parseProjectSelector("tta"), {
      kind: "project",
      selector: "tta",
      displayName: "tta",
      path: undefined,
    });
  });

  it("parses Rust --inventory=json payloads and filters out vicinae windows", () => {
    const snapshot = parseInventoryJson(
      JSON.stringify({
        schema_version: 1,
        now: 1_700_000_000,
        windows: [
          {
            backend: "umbriel",
            socket: "/run/umbriel.sock",
            id: "w1",
            title: "tta - Ghostty",
            short_title: "tta",
            app_id: "com.mitchellh.ghostty",
            active: true,
          },
          {
            backend: "umbriel",
            socket: "/run/umbriel.sock",
            id: "w-self",
            title: "Vicinae",
            short_title: "Vicinae",
            app_id: "vicinae",
            active: false,
          },
        ],
        workspaces: [
          {
            selector: "tta",
            group: "tta",
            attached: 2,
            is_attached: true,
            windows: 4,
            created: 1_699_990_000,
            activity: 1_699_999_940,
            views: [{ id: "$1" }, { id: "$2" }],
          },
        ],
        projects: [
          {
            selector: "@1/shared",
            name: "shared",
            root_slot: 1,
            path: "/home/alice/src/shared",
          },
        ],
        health: {
          windows: { ok: true, backend: "umbriel" },
          sessions: { ok: true },
          projects: { ok: true, complete: true },
          warnings: [],
        },
      }),
    );

    assert.equal(snapshot.windows.length, 1);
    assert.equal(snapshot.windows[0].id, "w1");
    assert.equal(snapshot.windows[0].source, "tta");
    assert.equal(snapshot.sessions.length, 1);
    assert.equal(snapshot.sessions[0].isAttached, true);
    assert.equal(snapshot.sessions[0].attached, 2);
    assert.equal(snapshot.sessions[0].windows, 4);
    assert.equal(snapshot.sessions[0].viewCount, 2);
    assert.equal(snapshot.projects[0].path, "/home/alice/src/shared");
  });

  it("parses project entries and diagnostics separately", () => {
    const entries = parseProjectEntries("@1/dup\nplain\n");
    assert.equal(entries.length, 2);
    assert.equal(entries[0].rootSlot, 1);
    assert.equal(entries[1].rootSlot, undefined);
    assert.deepEqual(parseDiagnostics("completion source failed: missing root\n\n"), [
      "completion source failed: missing root",
    ]);
  });

  it("extracts short window title before ' - '", () => {
    assert.equal(extractShortTitle("tta - Ghostty"), "tta");
    assert.equal(extractShortTitle("plain title"), "plain title");
  });
});

describe("staged filter and ranking", () => {
  it("ranks exact > prefix > boundary > substring > simplified", () => {
    const exact = scoreField("tta", "tta");
    const prefix = scoreField("tta-runner", "tta");
    const boundary = scoreField("my-tta", "tta");
    const substring = scoreField("catta", "tta");
    const simplified = scoreField("t-t-a", "tta");

    assert.ok(exact && prefix && boundary && substring && simplified);
    assert.ok(exact.stage < prefix.stage);
    assert.ok(prefix.stage < boundary.stage);
    assert.ok(boundary.stage < substring.stage);
    assert.ok(substring.stage < simplified.stage);
  });

  it("filters and ranks windows, sessions, and projects cleanly", () => {
    const snapshot: InventorySnapshot = {
      now: 1_700_000_000,
      windows: [
        {
          kind: "window",
          key: "tta:umbriel:w1",
          source: "tta",
          id: "w1",
          title: "GitHub - Mozilla Firefox",
          shortTitle: "GitHub",
          appName: "Firefox",
          appId: "firefox",
          active: false,
        },
        {
          kind: "window",
          key: "tta:umbriel:w2",
          source: "tta",
          id: "w2",
          title: "tta - Ghostty",
          shortTitle: "tta",
          appName: "Ghostty",
          appId: "com.mitchellh.ghostty",
          active: false,
        },
      ],
      sessions: [
        {
          kind: "session",
          selector: "my-tta-dev",
          attached: 0,
          isAttached: false,
          windows: 1,
          viewCount: 1,
        },
        {
          kind: "session",
          selector: "tta",
          attached: 1,
          isAttached: true,
          windows: 3,
          viewCount: 1,
        },
      ],
      projects: [
        { kind: "project", selector: "pipewire-native", displayName: "pipewire-native" },
        { kind: "project", selector: "@1/tta", displayName: "tta", rootSlot: 1 },
      ],
      health: {
        windows: { ok: true, warnings: [] },
        sessions: { ok: true, warnings: [] },
        projects: { ok: true, warnings: [] },
      },
    };

    const forTta = filterInventory(snapshot, "tta", "all");
    assert.deepEqual(
      forTta.windows.map((w) => w.id),
      ["w2"],
    );
    assert.deepEqual(
      forTta.sessions.map((s) => s.selector),
      ["tta", "my-tta-dev"],
    );
    assert.deepEqual(
      forTta.projects.map((p) => p.selector),
      ["@1/tta"],
    );

    const simplified = filterInventory(snapshot, "pipewirenative", "projects");
    assert.deepEqual(
      simplified.projects.map((p) => p.selector),
      ["pipewire-native"],
    );
    assert.equal(simplified.windows.length, 0);
    assert.equal(simplified.sessions.length, 0);

    const multiToken = filterInventory(snapshot, "firefox github", "windows");
    assert.deepEqual(
      multiToken.windows.map((w) => w.id),
      ["w1"],
    );
  });
});
