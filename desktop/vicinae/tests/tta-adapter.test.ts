import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { chmodSync, existsSync, mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";

import { queryTtaInventory, resolveTtaBinary } from "../src/adapters/tta.ts";

describe("tta subprocess adapter", () => {
  it("resolves fallback ~/.local/bin/tta when PATH does not contain tta", () => {
    const tmp = mkdtempSync(path.join(os.tmpdir(), "tta-vicinae-bin-"));
    try {
      const localBin = path.join(tmp, ".local", "bin");
      mkdirSync(localBin, { recursive: true });
      const fakeTta = path.join(localBin, "tta");
      writeFileSync(fakeTta, "#!/bin/sh\nexit 0\n");
      chmodSync(fakeTta, 0o755);

      assert.equal(resolveTtaBinary("tta", "/nonexistent", tmp), fakeTta);
      assert.equal(resolveTtaBinary(undefined, "/nonexistent", tmp), fakeTta);
      assert.equal(resolveTtaBinary("~/custom/tta", "/nonexistent", tmp), `${tmp}/custom/tta`);
    } finally {
      rmSync(tmp, { recursive: true, force: true });
    }
  });

  it("queries structured --inventory=json from the freshly built Rust tta binary", async () => {
    const builtTta = path.resolve(import.meta.dirname, "../../../target/debug/tta");
    if (!existsSync(builtTta)) {
      return;
    }
    const tmp = mkdtempSync(path.join(os.tmpdir(), "tta-vicinae-rust-inv-"));
    try {
      const root1 = path.join(tmp, "root1");
      const root2 = path.join(tmp, "root2");
      mkdirSync(path.join(root1, "shared"), { recursive: true });
      mkdirSync(path.join(root1, "alpha"), { recursive: true });
      mkdirSync(path.join(root1, "--dash"), { recursive: true });
      mkdirSync(path.join(root2, "shared"), { recursive: true });
      mkdirSync(path.join(root2, "beta"), { recursive: true });

      const { snapshot, usedLegacyFallback } = await queryTtaInventory(
        {
          ttaBin: builtTta,
          roots: [root1, root2],
          socketPath: path.join(tmp, "nonexistent-socket"),
        },
        { showWindows: false },
      );

      assert.equal(usedLegacyFallback, false);
      assert.equal(snapshot.health.projects.ok, true);
      const selectors = snapshot.projects.map((p) => p.selector);
      assert.ok(selectors.includes("alpha"));
      assert.ok(selectors.includes("beta"));
      assert.ok(selectors.includes("--dash"));
      assert.ok(selectors.includes("@1/shared"));
      assert.ok(selectors.includes("@2/shared"));
      const shared1 = snapshot.projects.find((p) => p.selector === "@1/shared");
      assert.ok(shared1?.path?.endsWith("/root1/shared"));
    } finally {
      rmSync(tmp, { recursive: true, force: true });
    }
  });

  it("falls back cleanly to legacy --completion-candidates when binary lacks --inventory", async () => {
    const tmp = mkdtempSync(path.join(os.tmpdir(), "tta-vicinae-legacy-"));
    try {
      const fakeTta = path.join(tmp, "legacy-tta");
      writeFileSync(
        fakeTta,
        `#!/bin/sh
for arg in "$@"; do
  case "$arg" in
    --inventory=*)
      printf "error: unexpected argument '--inventory=json' found\\n" >&2
      exit 2
      ;;
  esac
done
mode=""
while [ $# -gt 0 ]; do
  case "$1" in
    --completion-candidates) mode="$2"; shift 2 ;;
    *) shift ;;
  esac
done
if [ "$mode" = "projects" ]; then
  printf '%s\\n' '@1/shared' 'alpha'
  exit 0
elif [ "$mode" = "session-aliases" ]; then
  printf '%s\\n' 'work'
  exit 0
fi
exit 1
`,
      );
      chmodSync(fakeTta, 0o755);

      const { snapshot, usedLegacyFallback } = await queryTtaInventory(
        { ttaBin: fakeTta, roots: ["/r1"] },
        { showWindows: false },
      );
      assert.equal(usedLegacyFallback, true);
      assert.deepEqual(
        snapshot.sessions.map((s) => s.selector),
        ["work"],
      );
      assert.deepEqual(
        snapshot.projects.map((p) => p.selector),
        ["@1/shared", "alpha"],
      );
    } finally {
      rmSync(tmp, { recursive: true, force: true });
    }
  });

  it("reports failure cleanly when binary is missing", async () => {
    const { snapshot } = await queryTtaInventory(
      { ttaBin: "/no/such/tta-binary", roots: [] },
      { showWindows: false },
    );
    assert.equal(snapshot.health.projects.ok, false);
    assert.ok(snapshot.health.projects.error);
    assert.equal(snapshot.projects.length, 0);
  });
});
