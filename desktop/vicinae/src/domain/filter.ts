import type {
  CategoryFilter,
  InventorySnapshot,
  ProjectEntry,
  SessionEntry,
  WindowEntry,
} from "./types.ts";

export type MatchScore = {
  readonly stage: number;
  readonly length: number;
};

export type FilteredInventory = {
  readonly windows: readonly WindowEntry[];
  readonly sessions: readonly SessionEntry[];
  readonly projects: readonly ProjectEntry[];
};

const SEPARATOR_CHARS = /[-_./:\s]/;

function simplify(text: string): string {
  return text.toLowerCase().replace(/[^a-z0-9]/g, "");
}

function hasBoundaryMatch(haystackLower: string, needleLower: string): boolean {
  let index = haystackLower.indexOf(needleLower);
  while (index !== -1) {
    if (index === 0 || SEPARATOR_CHARS.test(haystackLower[index - 1])) {
      return true;
    }
    index = haystackLower.indexOf(needleLower, index + 1);
  }
  return false;
}

/**
 * Four-stage case-insensitive matcher inspired by tta's shortest-match ranking
 * and dl's staged zsh completion:
 *   0 = exact
 *   1 = prefix
 *   2 = word/separator boundary (e.g. `pds` -> `tranquil-pds`)
 *   3 = substring
 *   4 = simplified punctuation-stripped fallback (e.g. `myproj` -> `my-proj`)
 */
export function scoreField(field: string, token: string): MatchScore | null {
  if (!field || !token) {
    return null;
  }
  const fieldLower = field.toLowerCase();
  const tokenLower = token.toLowerCase();
  const length = field.length;

  if (fieldLower === tokenLower) {
    return { stage: 0, length };
  }
  if (fieldLower.startsWith(tokenLower)) {
    return { stage: 1, length };
  }
  if (hasBoundaryMatch(fieldLower, tokenLower)) {
    return { stage: 2, length };
  }
  if (fieldLower.includes(tokenLower)) {
    return { stage: 3, length };
  }

  const simplifiedToken = simplify(token);
  if (simplifiedToken.length > 0) {
    const simplifiedField = simplify(field);
    if (simplifiedField.startsWith(simplifiedToken)) {
      return { stage: 4, length };
    }
    if (simplifiedField.includes(simplifiedToken)) {
      return { stage: 5, length };
    }
  }

  return null;
}

function bestFieldScore(fields: readonly (string | undefined)[], token: string): MatchScore | null {
  let best: MatchScore | null = null;
  for (const field of fields) {
    if (!field) {
      continue;
    }
    const candidate = scoreField(field, token);
    if (!candidate) {
      continue;
    }
    if (
      !best ||
      candidate.stage < best.stage ||
      (candidate.stage === best.stage && candidate.length < best.length)
    ) {
      best = candidate;
    }
  }
  return best;
}

export function scoreFields(
  fields: readonly (string | undefined)[],
  query: string,
): MatchScore | null {
  const tokens = query
    .trim()
    .split(/\s+/)
    .filter((token) => token.length > 0);
  if (tokens.length === 0) {
    return { stage: 0, length: 0 };
  }

  let worstStage = 0;
  let totalLength = 0;
  for (const token of tokens) {
    const score = bestFieldScore(fields, token);
    if (!score) {
      return null;
    }
    if (score.stage > worstStage) {
      worstStage = score.stage;
    }
    totalLength += score.length;
  }

  return { stage: worstStage, length: totalLength };
}

function rankItems<T>(
  items: readonly T[],
  query: string,
  extractFields: (item: T) => readonly (string | undefined)[],
): T[] {
  const trimmed = query.trim();
  if (trimmed.length === 0) {
    return [...items];
  }

  const scored: Array<{ item: T; score: MatchScore; index: number }> = [];
  for (let index = 0; index < items.length; index++) {
    const item = items[index];
    const score = scoreFields(extractFields(item), trimmed);
    if (score) {
      scored.push({ item, score, index });
    }
  }

  scored.sort((a, b) => {
    if (a.score.stage !== b.score.stage) {
      return a.score.stage - b.score.stage;
    }
    if (a.score.length !== b.score.length) {
      return a.score.length - b.score.length;
    }
    return a.index - b.index;
  });

  return scored.map((entry) => entry.item);
}

export function filterInventory(
  snapshot: InventorySnapshot,
  query: string,
  category: CategoryFilter,
): FilteredInventory {
  const windows =
    category === "all" || category === "windows"
      ? rankItems(snapshot.windows, query, (win) => [
          win.shortTitle,
          win.title,
          win.appName,
          win.appId,
        ])
      : [];

  const sessions =
    category === "all" || category === "sessions"
      ? rankItems(snapshot.sessions, query, (session) => [session.selector])
      : [];

  const projects =
    category === "all" || category === "projects"
      ? rankItems(snapshot.projects, query, (project) => [
          project.displayName,
          project.selector,
        ])
      : [];

  return { windows, sessions, projects };
}
