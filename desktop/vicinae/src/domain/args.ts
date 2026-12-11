import type { TtaContext } from "./types.ts";

export type CandidateDomain = "session-aliases" | "sessions" | "projects";

export type LaunchOptions = {
  readonly newTerminal?: boolean;
  readonly focusWindow?: boolean;
  readonly group?: boolean;
  readonly scaffold?: "default" | "false" | string;
};

export function expandHome(input: string, homeDir: string): string {
  if (input === "~") {
    return homeDir;
  }
  if (input.startsWith("~/")) {
    return `${homeDir.replace(/\/+$/, "")}${input.slice(1)}`;
  }
  return input;
}

export function abbreviateHome(input: string, homeDir: string): string {
  const normalizedHome = homeDir.replace(/\/+$/, "");
  if (input === normalizedHome) {
    return "~";
  }
  if (input.startsWith(`${normalizedHome}/`)) {
    return `~${input.slice(normalizedHome.length)}`;
  }
  return input;
}

export function parseRootsPreference(raw: string | undefined, homeDir: string): string[] {
  if (!raw) {
    return [];
  }
  return raw
    .split(/[\n:]/)
    .map((segment) => segment.trim())
    .filter((segment) => segment.length > 0)
    .map((segment) => expandHome(segment, homeDir));
}

export function buildContextArgs(context: Omit<TtaContext, "ttaBin">): string[] {
  const args: string[] = [];
  for (const root of context.roots) {
    if (root.length > 0) {
      args.push("--root", root);
    }
  }
  if (context.socketPath && context.socketPath.trim().length > 0) {
    args.push("--socket-path", context.socketPath.trim());
  } else if (context.socketName && context.socketName.trim().length > 0) {
    args.push("--socket-name", context.socketName.trim());
  }
  return args;
}

export function buildCandidateArgs(
  context: Omit<TtaContext, "ttaBin">,
  domain: CandidateDomain,
): string[] {
  return [...buildContextArgs(context), "--completion-candidates", domain];
}

export function buildInventoryArgs(
  context: Omit<TtaContext, "ttaBin">,
  options: { readonly showWindows?: boolean } = {},
): string[] {
  const args = buildContextArgs(context);
  if (options.showWindows === false) {
    args.push("--focus-window=false");
  }
  args.push("--inventory=json");
  return args;
}

export function buildWindowFocusArgv(
  ttaBin: string,
  target: { readonly backend: string; readonly socket: string; readonly id: string },
): string[] {
  return [ttaBin, "--focus-window-id", target.backend, "--", target.socket, target.id];
}

export function buildLaunchArgv(
  context: TtaContext,
  selector: string,
  options: LaunchOptions = {},
): string[] {
  const argv: string[] = [context.ttaBin, ...buildContextArgs(context)];

  if (options.newTerminal) {
    argv.push("--new-terminal");
    if (context.terminalProgram && context.terminalProgram.trim().length > 0) {
      argv.push("--terminal-program", context.terminalProgram.trim());
    }
  }
  if (options.focusWindow !== undefined) {
    argv.push(`--focus-window=${options.focusWindow ? "true" : "false"}`);
  }
  if (options.group !== undefined) {
    argv.push(`--group=${options.group ? "true" : "false"}`);
  }
  if (options.scaffold !== undefined) {
    if (options.scaffold === "default") {
      argv.push("--scaffold");
    } else {
      argv.push(`--scaffold=${options.scaffold}`);
    }
  }

  // Always terminate option parsing before the selector so names starting with
  // `-` or containing spaces/punctuation are preserved as a single literal arg.
  argv.push("--", selector);
  return argv;
}

export function looksLikePath(query: string): boolean {
  const trimmed = query.trim();
  return trimmed === "~" || trimmed.startsWith("~/") || trimmed.startsWith("/");
}

export function prepareDirectSelector(query: string, homeDir: string): string {
  const trimmed = query.trim();
  if (looksLikePath(trimmed)) {
    return expandHome(trimmed, homeDir);
  }
  return trimmed;
}

export function formatRelativeTime(epochSeconds: number | undefined, nowSeconds: number): string {
  if (epochSeconds === undefined) {
    return "";
  }
  const delta = Math.max(0, Math.floor(nowSeconds - epochSeconds));
  if (delta < 60) {
    return "just now";
  }
  if (delta < 3600) {
    return `${Math.floor(delta / 60)}m ago`;
  }
  if (delta < 86400) {
    return `${Math.floor(delta / 3600)}h ago`;
  }
  return `${Math.floor(delta / 86400)}d ago`;
}

export function shellQuoteArg(arg: string): string {
  if (/^[A-Za-z0-9_./:@=+-]+$/.test(arg)) {
    return arg;
  }
  return `'${arg.replace(/'/g, `'\\''`)}'`;
}

export function formatShellCommand(argv: readonly string[]): string {
  return argv.map(shellQuoteArg).join(" ");
}
