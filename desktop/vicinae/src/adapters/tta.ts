import { execFile } from "node:child_process";
import { accessSync, constants as fsConstants } from "node:fs";
import os from "node:os";
import path from "node:path";

import {
  buildCandidateArgs,
  buildInventoryArgs,
  expandHome,
  type CandidateDomain,
} from "../domain/args.ts";
import {
  parseDiagnostics,
  parseInventoryJson,
  parseProjectEntries,
  parseSessionEntries,
} from "../domain/candidates.ts";
import type {
  InventorySnapshot,
  ProjectEntry,
  SessionEntry,
  SourceHealth,
  TtaContext,
} from "../domain/types.ts";

const QUERY_TIMEOUT_MS = 4000;
const QUERY_MAX_BUFFER_BYTES = 4 * 1024 * 1024;

function isExecutable(filePath: string): boolean {
  try {
    accessSync(filePath, fsConstants.X_OK);
    return true;
  } catch {
    return false;
  }
}

export function resolveTtaBinary(
  configured: string | undefined,
  envPath: string = process.env.PATH ?? "",
  homeDir: string = os.homedir(),
): string {
  const trimmed = configured?.trim();

  if (trimmed && trimmed !== "tta") {
    return expandHome(trimmed, homeDir);
  }

  const pathEntries = envPath.split(path.delimiter).filter(Boolean);
  const candidates = [
    ...pathEntries.map((dir) => path.join(dir, "tta")),
    path.join(homeDir, ".local", "bin", "tta"),
    path.join(homeDir, ".cargo", "bin", "tta"),
  ];

  for (const candidate of candidates) {
    if (isExecutable(candidate)) {
      return candidate;
    }
  }

  return trimmed || "tta";
}

export type ExecResult = {
  readonly stdout: string;
  readonly stderr: string;
  readonly error?: string;
};

function runExecFile(
  program: string,
  args: readonly string[],
  signal?: AbortSignal,
): Promise<ExecResult> {
  return new Promise((resolve, reject) => {
    execFile(
      program,
      [...args],
      {
        timeout: QUERY_TIMEOUT_MS,
        maxBuffer: QUERY_MAX_BUFFER_BYTES,
        encoding: "utf8",
        signal,
      },
      (error, stdout, stderr) => {
        if (error) {
          if (error.name === "AbortError" || signal?.aborted) {
            reject(error);
            return;
          }
          const detail = stderr.trim() || error.message;
          resolve({
            stdout: stdout ?? "",
            stderr: stderr ?? "",
            error: detail,
          });
          return;
        }
        resolve({ stdout: stdout ?? "", stderr: stderr ?? "" });
      },
    );
  });
}

export async function runTtaAction(argv: readonly string[]): Promise<void> {
  if (argv.length === 0) {
    throw new Error("empty tta command");
  }
  const result = await runExecFile(argv[0], argv.slice(1));
  if (result.error) {
    throw new Error(result.error);
  }
}

export async function queryTtaSessions(
  context: TtaContext,
  signal?: AbortSignal,
): Promise<{ readonly sessions: readonly SessionEntry[]; readonly health: SourceHealth }> {
  const result = await runExecFile(
    context.ttaBin,
    buildCandidateArgs(context, "session-aliases"),
    signal,
  );
  return {
    sessions: parseSessionEntries(result.stdout),
    health: {
      ok: !result.error,
      error: result.error,
      warnings: parseDiagnostics(result.stderr),
    },
  };
}

export async function queryTtaProjects(
  context: TtaContext,
  signal?: AbortSignal,
): Promise<{ readonly projects: readonly ProjectEntry[]; readonly health: SourceHealth }> {
  const result = await runExecFile(context.ttaBin, buildCandidateArgs(context, "projects"), signal);
  return {
    projects: parseProjectEntries(result.stdout),
    health: {
      ok: !result.error,
      error: result.error,
      warnings: parseDiagnostics(result.stderr),
    },
  };
}

export type TtaInventoryResult = {
  readonly snapshot: InventorySnapshot;
  readonly usedLegacyFallback: boolean;
};

/**
 * Primary Rust-backed inventory query (`tta --inventory=json`). Falls back to
 * legacy `--completion-candidates` queries only when running against an older
 * `tta` binary that does not yet recognize `--inventory`.
 */
export async function queryTtaInventory(
  context: TtaContext,
  options: { readonly showWindows: boolean; readonly signal?: AbortSignal },
): Promise<TtaInventoryResult> {
  const args = buildInventoryArgs(context, { showWindows: options.showWindows });
  const result = await runExecFile(context.ttaBin, args, options.signal);

  if (!result.error && result.stdout.trim().length > 0) {
    return {
      snapshot: parseInventoryJson(result.stdout),
      usedLegacyFallback: false,
    };
  }

  const unrecognizedFlag =
    result.error?.includes("unexpected argument '--inventory") ||
    result.stderr.includes("unexpected argument '--inventory");

  if (!unrecognizedFlag) {
    return {
      snapshot: {
        now: Math.floor(Date.now() / 1000),
        windows: [],
        sessions: [],
        projects: [],
        health: {
          windows: { ok: false, error: result.error, warnings: [] },
          sessions: { ok: false, error: result.error, warnings: [] },
          projects: { ok: false, error: result.error, warnings: [] },
        },
      },
      usedLegacyFallback: false,
    };
  }

  const [sessionsRes, projectsRes] = await Promise.all([
    queryTtaSessions(context, options.signal),
    queryTtaProjects(context, options.signal),
  ]);

  return {
    snapshot: {
      now: Math.floor(Date.now() / 1000),
      windows: [],
      sessions: sessionsRes.sessions,
      projects: projectsRes.projects,
      health: {
        windows: { ok: false, error: "legacy tta binary lacks --inventory=json", warnings: [] },
        sessions: sessionsRes.health,
        projects: projectsRes.health,
      },
    },
    usedLegacyFallback: true,
  };
}
