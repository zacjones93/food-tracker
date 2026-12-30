import { coverage } from "./coverage.cjs";
import assert from "node:assert/strict";
import { once } from "node:events";
import { createServer } from "node:http";
import { test, type TestContext } from "node:test";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";

import {
  mobilePayloadSchemas,
  mobileSyncRequestSchema,
  type MobileEntityType,
} from "../../web/src/lib/mobile-sync-contract";
import {
  FOOD_PLANNING_ENTITIES,
  FOOD_PLANNING_OPERATIONS,
  FOOD_PLANNING_MUTABLE_FIELDS,
} from "../../web/src/lib/food-planning/mutation";

import { actions, householdTools, descriptions } from "../../web/src/lib/mcp-actions";
const updatedAt = "2026-12-01T00:00:00.000Z";
const snapshot = {
  activeTeam: { id: "t", name: "Household" },
  user: { email: "sensitive" },
  recipes: [
    { id: "r", name: "Soup", updatedAt, ingredients: [{ items: ["lentils"] }], recipeBody: "Boil" },
    { id: "s", name: "Shared lentils", readOnly: true, ingredients: [] },
  ],
  weeks: [{ id: "w", name: "Week", status: "current" }],
  weekRecipes: [{ id: "meal", recipeId: "r", weekId: "w", made: false, order: 0, updatedAt }],
  groceryItems: [{ id: "g", weekId: "w", name: "Salt", checked: false, order: null, updatedAt }],
  recipeBooks: [
    { id: "b", name: "Dinner", readOnly: false, updatedAt },
    { id: "global", name: "Global", readOnly: true, updatedAt },
    { id: "legacy", name: "Unmarked", updatedAt },
  ],
  recipeRelations: [],
  groceryTemplates: [
    {
      id: "list",
      readOnly: true,
      updatedAt,
      name: "Weekly",
      isDefault: false,
      template: [{ category: "Fruit", order: -1, items: [{ name: "Pear", order: -2 }] }],
    },
  ],
  versions: [{ entityType: "groceryItem", entityId: "g", version: 4 }],
};

async function fixture({ t, writes = false }: { t: TestContext; writes?: boolean }) {
  const requests: { mutations: [{ mutationId: string }] }[] = [];
  let status = 200;
  let origin = "";
  const api = createServer(async (req, res) => {
    assert.equal(req.headers.cookie, "session=fake:session");
    assert.equal(req.headers.origin, origin);
    res.statusCode = status;
    if (status !== 200) return res.end("sensitive");
    if (req.method === "GET") {
      assert.equal(req.url, "/api");
      return res.end(JSON.stringify(snapshot));
    }
    assert.equal(req.url, "/api/mobile/sync");
    let raw = "";
    for await (const chunk of req) raw += chunk;
    const body = JSON.parse(raw);
    mobileSyncRequestSchema.parse(body);
    requests.push(body);
    const [mutation] = body.mutations;
    res.end(
      JSON.stringify(
        mutation.payload.checked === false
          ? { conflicts: [{}], acknowledged: [] }
          : {
              conflicts: [],
              acknowledged: [{ mutationId: mutation.mutationId, serverEntityId: "g", version: 5 }],
              workspace: snapshot,
            },
      ),
    );
  });
  api.listen(0, "127.0.0.1");
  await once(api, "listening");
  const addr = api.address();
  assert.ok(addr && typeof addr === "object");
  origin = "http://127.0.0.1:" + addr.port;
  const client = new Client({ name: "test", version: "1" });
  t.after(async () => {
    await client.close();
    api.close();
  });
  await client.connect(
    new StdioClientTransport({
      command: process.execPath,
      args: ["dist/index.js"],
      env: {
        TZ: "America/Boise",
        LADLE_SESSION: "fake:session",
        LADLE_URL: origin,
        LADLE_ALLOW_WRITES: String(writes),
      },
    }),
  );
  return {
    client,
    requests,
    setStatus(value: number) {
      status = value;
    },
  };
}

test("read-only discovery and scoped workspace projections", async (t) => {
  const { client, setStatus } = await fixture({ t });
  const { tools } = await client.listTools();
  const resources = await client.callTool({ name: "list_planning_resources", arguments: {} });
  assert.match(JSON.stringify(resources), /Dinner/);
  assert.match(JSON.stringify(resources), /Pear/);
  assert.ok(tools.every((tool) => tool.annotations?.readOnlyHint));
  const search = await client.callTool({ name: "search_recipes", arguments: { query: "lentils" } });
  assert.match(JSON.stringify(search), /Soup/);
  assert.doesNotMatch(JSON.stringify(search), /Shared|sensitive|Boil/);
  const week = await client.callTool({ name: "get_week", arguments: { weekId: "w" } });
  assert.match(JSON.stringify(week), /Soup/);
  assert.match(JSON.stringify(week), /baseVersion.":4/);
  const detail = await client.callTool({ name: "get_recipe", arguments: { recipeId: "r" } });
  assert.match(JSON.stringify(detail), /Boil/);
  const weeks = await client.callTool({ name: "list_weeks", arguments: { status: "current" } });
  assert.match(JSON.stringify(weeks), /Household/);
  setStatus(401);
  const error = await client.callTool({ name: "list_weeks", arguments: {} });
  assert.equal(error.isError, true);
  assert.doesNotMatch(JSON.stringify(error), /sensitive|fake:session/);
});

test("writes use the selected household, original revision and explicit acknowledgement", async (t) => {
  const { client, requests, setStatus } = await fixture({ t, writes: true });

  const args = { teamId: "t", serverEntityId: "g", checked: true, baseVersion: 4, baseUpdatedAt: updatedAt };
  const name = "set_grocery_checked";
  const reply = await client.callTool({ name, arguments: args });
  assert.ok(!reply.isError);
  assert.doesNotMatch(JSON.stringify(reply), /sensitive/);
  assert.deepEqual(requests[0], {
    client: "rune",
    expectedTeamId: "t",
    mutations: [
      {
        mutationId: requests[0].mutations[0].mutationId,
        entityType: "groceryItem",
        operation: "update",
        serverEntityId: "g",
        baseVersion: 4,
        baseUpdatedAt: updatedAt,
        payload: { checked: true },
      },
    ],
  });
  const conflict = await client.callTool({ name, arguments: { ...args, checked: false } });
  assert.equal(conflict.isError, true);
  assert.match(JSON.stringify(conflict), /conflict/);
  const create = await client.callTool({
    name: "create_recipe",
    arguments: { teamId: "t", name: "Soup", ingredients: [] },
  });
  assert.ok(!create.isError);
  assert.match(JSON.stringify(requests[2]), /"visibility":"private"/);
  setStatus(409);
  assert.equal((await client.callTool({ name, arguments: args })).isError, true);
});

test("planning tools send one scoped mutation per call", async (t) => {
  const { client, requests } = await fixture({ t, writes: true });
  const cases = [
    ["create_recipe_book", { name: "New book" }, "recipeBook"],
    ["link_recipes", { mainRecipeId: "a", sideRecipeId: "b" }, "recipeRelation"],
    ["create_grocery_template", { name: "Essentials", template: [] }, "groceryTemplate"],
    ["create_week", { name: "Next week", startDate: "2026-12-01", endDate: "2026-12-07" }, "week"],
    ["schedule_meal", { weekId: "w", recipeId: "r", scheduledDate: "2026-12-02" }, "weekRecipe"],
    ["add_grocery", { weekId: "w", name: "Milk" }, "groceryItem"],
    [
      "set_meal_made",
      { serverEntityId: "meal", baseVersion: 0, baseUpdatedAt: updatedAt, made: true },
      "weekRecipe",
    ],
  ] as const;
  for (const [name, args, entityType] of cases) {
    const reply = await client.callTool({ name, arguments: { teamId: "t", ...args } });
    assert.ok(!reply.isError, JSON.stringify(reply));
    assert.equal(requests.at(-1)?.mutations.length, 1);
    assert.match(JSON.stringify(requests.at(-1)), new RegExp('"entityType":"' + entityType + '"'));
  }
  assert.equal(new Set(requests.map((r) => r.mutations[0].mutationId)).size, cases.length);
});

// All mobile creates must have a tool. Keep household defaults and historical counters out of tool inputs.
const creates = {
  recipe: ["create_recipe", ["visibility", "lastMadeDate", "mealsEatenCount"]],
  week: ["create_week", ["status"]],
  weekRecipe: ["schedule_meal", []],
  groceryItem: ["add_grocery", []],
  groceryTemplate: ["create_grocery_template", ["isDefault"]],
  recipeRelation: ["link_recipes", []],
  recipeBook: ["create_recipe_book", []],
} satisfies Record<MobileEntityType, [string, string[]]>;

test("MCP discovery covers the app planning contract with explicit write boundaries", async (t) => {
  const { client } = await fixture({ t, writes: true });
  const { tools } = await client.listTools();
  const inputs = new Map(
    tools
      .filter((tool) => !tool.annotations?.readOnlyHint)
      .map((tool) => [tool.name, tool.inputSchema.properties]),
  );
  // Household commands are validated by the app separately from planning sync.
  assert.deepEqual(new Set(FOOD_PLANNING_ENTITIES), new Set([...Object.keys(creates), "teamSettings"]));
  assert.deepEqual(new Set(FOOD_PLANNING_OPERATIONS), new Set(["create", "update", "delete"]));
  for (const [key, schema] of Object.entries(mobilePayloadSchemas)) {
    const entity = key as MobileEntityType;
    const [name, excluded]: [string, string[]] = creates[entity];
    const fields = Object.keys(schema.shape);
    for (const field of FOOD_PLANNING_MUTABLE_FIELDS[entity])
      assert.ok(fields.includes(field), entity + "." + field + " needs mobile sync coverage");
    const properties = inputs.get(name);
    assert.ok(properties, name);
    assert.deepEqual(
      Object.keys(properties).sort(),
      ["teamId", ...fields.filter((f) => !excluded.includes(f))].sort(),
      name,
    );
    inputs.delete(name);
  }
  for (const name of [
    "recipe",
    "week",
    "scheduled_meal",
    "grocery_item",
    "grocery_template",
    "recipe_book",
    "recipe_relation",
  ]) {
    assert.ok(inputs.delete("update_" + name));
    assert.ok(inputs.delete("delete_" + name));
  }
  const names = tools.map((tool) => tool.name);
  for (const name of [
    ...Object.keys(coverage),
    ...Object.keys(descriptions),
    ...Object.values(householdTools),
  ])
    assert.ok(names.includes(name), name);
  assert.equal(actions.household.options.length, Object.keys(householdTools).length);
  assert.ok(names.includes("set_grocery_checked") && names.includes("set_meal_made"));
});

test("meal and week dates keep the selected calendar day in Boise", async (t) => {
  const { client, requests } = await fixture({ t, writes: true });
  const startDate = "2026-12-02",
    endDate = "2026-12-08";
  await client.callTool({
    name: "create_week",
    arguments: { teamId: "t", name: "Week", startDate, endDate },
  });
  await client.callTool({
    name: "schedule_meal",
    arguments: { teamId: "t", weekId: "w", recipeId: "r", scheduledDate: startDate },
  });
  const day = new Intl.DateTimeFormat("sv-SE", { timeZone: "America/Boise" });
  const [week, meal] = requests.map((r) => mobileSyncRequestSchema.parse(r).mutations[0].payload);
  assert.equal(day.format(new Date(String(week.startDate))), startDate);
  assert.equal(day.format(new Date(String(week.endDate))), endDate);
  assert.equal(day.format(new Date(String(meal.scheduledDate))), startDate);
});

test("edit and delete use the revision read from the workspace", async (t) => {
  const { client, requests } = await fixture({ t, writes: true });
  const details = await client.callTool({
    name: "get_edit_details",
    arguments: { entityType: "recipe", id: "r" },
  });
  const [{ text }] = details.content as { text: string }[];
  const { teamId, serverEntityId, baseVersion, baseUpdatedAt } = JSON.parse(text);
  assert.equal(baseUpdatedAt, updatedAt);
  for (const operation of ["update", "delete"]) {
    const result = await client.callTool({
      name: operation + "_recipe",
      arguments: {
        teamId,
        serverEntityId,
        baseVersion,
        baseUpdatedAt,
        ...(operation === "update" ? { changes: { name: "Bean soup" } } : {}),
      },
    });
    assert.ok(!result.isError, JSON.stringify(result));
    assert.match(JSON.stringify(requests.at(-1)), new RegExp('"operation":"' + operation + '"'));
  }
});

test("shared and unmarked catalog records cannot provide edit revisions", async (t) => {
  const { client } = await fixture({ t, writes: true });
  for (const [entityType, id] of [
    ["recipeBook", "global"],
    ["recipeBook", "legacy"],
    ["groceryTemplate", "list"],
    ["recipe", "s"],
    ["recipeBook", "b"],
  ]) {
    const result = await client.callTool({ name: "get_edit_details", arguments: { entityType, id } });
    assert.equal(!!result.isError, id !== "b", id);
  }
});
test("creation and editing use the same UTC calendar convention", async (t) => {
  const { client, requests } = await fixture({ t, writes: true });
  const day = "2026-12-02";
  for (const [name, args] of [
    ["schedule_meal", { recipeId: "r", weekId: "w", scheduledDate: day }],
    [
      "update_scheduled_meal",
      { serverEntityId: "meal", baseVersion: 0, baseUpdatedAt: updatedAt, changes: { scheduledDate: day } },
    ],
  ] as const) {
    const res = await client.callTool({ name, arguments: { teamId: "t", ...args } });
    assert.ok(!res.isError, JSON.stringify(res));
    assert.match(JSON.stringify(requests.at(-1)), /2026-12-02T12:00:00.000Z/);
  }
});
