import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { DatabaseSync } from "node:sqlite";
import test from "node:test";
import { drizzle } from "drizzle-orm/sqlite-proxy";
import * as schema from "../../src/db/schema";
import { mobileMutationSchema } from "../../src/lib/mobile-sync-contract";

test("sync rejects shared books even after a stale deletion marker", async (t) => {
  const sqlite = new DatabaseSync(":memory:");
  t.after(() => sqlite.close());
  sqlite.exec(`
    CREATE TABLE recipe_books(id PRIMARY KEY, clientId, teamId, name, createdAt, updatedAt);
    CREATE TABLE sync_entities(teamId, entityType, entityId, clientId, version, deletedAt, updatedAt, PRIMARY KEY(teamId,entityType,entityId));
    CREATE TABLE sync_mutations(id PRIMARY KEY, teamId,userId,entityType,operation,clientEntityId,serverEntityId,result,appliedAt);
    CREATE TABLE sync_changes(sequence INTEGER PRIMARY KEY,teamId,entityType,entityId,version,operation,changedFields,serverUpdatedAt);
    INSERT INTO recipe_books VALUES ('global',NULL,NULL,'Shared',1,1), ('foreign',NULL,'other','Other book',1,1), ('own',NULL,'home','Mine',1,1);
    INSERT INTO sync_entities VALUES ('home','recipeBook','foreign',NULL,1,1,1);
  `);
  const db = drizzle(
    async (sql, params, method) => {
      const stmt = sqlite.prepare(sql);
      stmt.setReturnArrays(true);
      if (method === "run") {
        stmt.run(...params);
        return { rows: [] };
      }
      return { rows: method === "get" ? stmt.get(...params) : stmt.all(...params) };
    },
    { schema },
  );
  // Load the real mutation handler with an isolated SQLite database and no Worker bindings.
  const hooks = registerHooks({
    resolve(specifier, context, next) {
      return specifier === "server-only"
        ? { url: "node:assert", shortCircuit: true }
        : next(specifier, context);
    },
  });
  const mocks = {
    "@/db": { getDB: () => db },
    "@/lib/mobile-auth": {},
    "@/lib/entitlements": {},
    "@/lib/dial-integration": {},
  };
  for (const [path, exports] of Object.entries(mocks)) {
    const key = require.resolve(path);
    require.cache[key] = { exports, loaded: true } as NodeModule;
    t.after(() => {
      delete require.cache[key];
    });
  }
  const { applyMobileMutations } =
    require("../../src/lib/mobile-sync") as typeof import("../../src/lib/mobile-sync");
  hooks.deregister();
  async function mutate({ serverEntityId, operation }: { serverEntityId: string; operation: string }) {
    return applyMobileMutations({
      teamId: "home",
      userId: "user",
      permissions: ["edit_recipes", "delete_recipes"],
      mutations: [
        mobileMutationSchema.parse({
          mutationId: crypto.randomUUID(),
          entityType: "recipeBook",
          serverEntityId,
          operation,
          baseVersion: 1,
          payload: operation === "update" ? { name: "Edited" } : {},
        }),
      ],
    });
  }
  for (const serverEntityId of ["global", "foreign"]) {
    for (const operation of ["delete", "update", "delete"]) {
      const result = await mutate({ serverEntityId, operation });
      assert.equal(result.acknowledged.length, 0);
      assert.equal(result.conflicts.length, 1);
    }
  }
  assert.equal(sqlite.prepare("SELECT count(*) AS n FROM sync_entities").get()?.n, 1);
  assert.equal(sqlite.prepare("SELECT count(*) AS n FROM sync_changes").get()?.n, 0);
  assert.equal(sqlite.prepare("SELECT count(*) AS n FROM recipe_books").get()?.n, 3);
  for (const operation of ["update", "delete"]) {
    const result = await mutate({ serverEntityId: "own", operation });
    assert.equal(result.acknowledged.length, 1);
  }
  assert.deepEqual(
    sqlite
      .prepare("SELECT name FROM recipe_books ORDER BY id")
      .all()
      .map((r) => r.name),
    ["Other book", "Shared"],
  );
});
