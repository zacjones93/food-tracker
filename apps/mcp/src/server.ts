import { registerAppTools, records } from "./app-tools.js";
import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { z } from "zod";

import {
  mobilePayloadSchemas as schemas,
  mobileSyncRequestSchema,
  mobileEntityTypeSchema,
  type MobileEntityType,
} from "../../web/src/lib/mobile-sync-contract";

const id = z.string().min(1).max(255);
const named = z.object({
  id,
  name: z.string(),
  updatedAt: z.string().nullish(),
  emoji: z.string().nullish(),
});
const week = named.extend({
  weekNumber: z.number().nullish(),
  status: z.string(),
  startDate: z.string().nullish(),
  endDate: z.string().nullish(),
});
const recipe = named.extend({
  visibility: z.string().optional(),
  recipeType: z.string().optional(),
  lastMadeDate: z.string().nullish(),
  mealsEatenCount: z.number().nullish(),
  sourceRecipeId: z.string().nullish(),
  tags: z.array(z.string()).nullish(),
  mealType: z.string().nullish(),
  difficulty: z.string().nullish(),
  readOnly: z.boolean().optional(),
  ingredients: z.unknown(),
  recipeBody: z.string().nullish(),
  recipeLink: z.string().nullish(),
  recipeBookId: z.string().nullish(),
  page: z.string().nullish(),
});
// Stored templates can come from either web or mobile, which validate sorting differently.
const ordered = z.object({ order: z.number().int() });
const storedTemplate = ordered
  .extend({ category: z.string(), items: ordered.extend({ name: z.string() }).array() })
  .array();

const entry = z.object({
  id,
  weekId: id,
  updatedAt: z.string().datetime().nullish(),
  order: z.number().nullable(),
});
export const workspace = z.object({
  activeTeam: named,
  weeks: week.array(),
  recipes: recipe.array(),
  weekRecipes: entry
    .extend({
      scheduledForWeekRecipeId: z.string().nullish(),
      sourceRecipeRelationId: z.string().nullish(),
      recipeId: id,
      made: z.boolean(),
      scheduledDate: z.string().nullish(),
    })
    .array(),
  groceryItems: entry
    .extend({ name: z.string(), checked: z.boolean(), category: z.string().nullish() })
    .array(),
  recipeBooks: named.array(),
  groceryTemplates: named.extend({ template: storedTemplate, isDefault: z.boolean() }).array(),
  recipeRelations: z
    .object({
      id,
      updatedAt: z.string().nullish(),
      ...schemas.recipeRelation.shape,
      relationType: z.string(),
    })
    .array(),
  versions: z.array(z.object({ entityType: z.string(), entityId: id, version: z.number() })),
});
const sync = z.object({
  acknowledged: z.array(z.object({ mutationId: id, serverEntityId: id, version: z.number() })),
  conflicts: z.array(z.unknown()),
});
const read = { readOnlyHint: true, openWorldHint: false };
const write = { readOnlyHint: false, destructiveHint: false, openWorldHint: false };
const paging = {
  offset: z.number().int().min(0).default(0),
  limit: z.number().int().min(1).max(100).default(25),
};
const target = { teamId: id.describe("Active household ID from list_weeks") };
const revision = { baseVersion: z.number().int().min(0), baseUpdatedAt: z.string().datetime() };
interface Options {
  writes: boolean;
  request: (body?: object) => Promise<Response>;
}

// Match the web planner's local noon convention for calendar days.
function localNoon(day: string) {
  return new Date(day + "T12:00:00").toISOString();
}

function result(value: unknown) {
  return { content: [{ type: "text" as const, text: JSON.stringify(value) }] };
}

export function createServer({ writes, request }: Options) {
  const server = new McpServer({ name: "list-to-ladle", version: "1.0.0" });

  async function api(body?: object) {
    const response = await request(body);
    if (response.status === 401) throw new Error("Sign in to List to Ladle and reconnect.");
    if (response.status === 409) throw new Error("Household or record changed. Read again.");
    if (response.status === 403) throw new Error("Access denied by List to Ladle.");
    if (!response.ok) throw new Error("List to Ladle returned HTTP " + response.status);
    return response.json();
  }

  async function load() {
    return workspace.parse(await api());
  }

  server.registerTool(
    "list_weeks",
    {
      description: "Get the active household and meal planning weeks.",
      annotations: read,
      inputSchema: { ...paging, status: schemas.week.shape.status },
    },
    async ({ status, offset, limit }) => {
      const { activeTeam, weeks } = await load();
      const matches = weeks.filter((w) => !status || w.status === status);
      return result({ activeTeam, total: matches.length, weeks: matches.slice(offset, offset + limit) });
    },
  );

  server.registerTool(
    "search_recipes",
    {
      description:
        "Search household recipes by name, tag, meal type or ingredient. Optionally include public recipes.",
      annotations: read,
      inputSchema: { ...paging, query: z.string().default(""), includePublic: z.boolean().default(false) },
    },
    async ({ query, includePublic, offset, limit }) => {
      const { activeTeam, recipes } = await load();
      const terms = query.toLowerCase().trim().split(/\s+/);
      const matches = recipes.filter((r) => {
        if (r.readOnly && !includePublic) return false;
        const text = [r.name, r.tags?.join(" "), r.mealType, JSON.stringify(r.ingredients)]
          .join(" ")
          .toLowerCase();
        return terms.every((term) => text.includes(term));
      });
      return result({
        activeTeam,
        total: matches.length,
        recipes: matches
          .slice(offset, offset + limit)
          .map(({ id, name, tags, mealType, difficulty, readOnly }) => ({
            id,
            name,
            tags,
            mealType,
            difficulty,
            readOnly,
          })),
      });
    },
  );

  server.registerTool(
    "get_recipe",
    {
      description: "Read ingredients, instructions and source for a recipe.",
      annotations: read,
      inputSchema: { recipeId: id },
    },
    async ({ recipeId }) => {
      const { activeTeam, recipes } = await load();
      const item = recipes.find((r) => r.id === recipeId);
      if (!item) throw new Error("Recipe unavailable.");
      return result({ activeTeam, recipe: item });
    },
  );

  server.registerTool(
    "get_week",
    {
      description: "Read scheduled meals and grocery checklist, including edit versions.",
      annotations: read,
      inputSchema: { weekId: id },
    },
    async ({ weekId }) => {
      const data = await load();
      const week = data.weeks.find((w) => w.id === weekId);
      if (!week) throw new Error("Week unavailable.");
      const versions = new Map(data.versions.map((v) => [v.entityType + "/" + v.entityId, v.version]));
      const names = new Map(data.recipes.map((r) => [r.id, r.name]));
      function withVersion(item: z.infer<typeof entry>) {
        const type = "recipeId" in item ? "weekRecipe" : "groceryItem";
        return { baseVersion: versions.get(type + "/" + item.id) ?? 0, baseUpdatedAt: item.updatedAt };
      }
      return result({
        activeTeam: data.activeTeam,
        week,
        meals: data.weekRecipes
          .filter((m) => m.weekId === weekId)
          .map((m) => ({ ...m, ...withVersion(m), name: names.get(m.recipeId) })),
        groceries: data.groceryItems
          .filter((g) => g.weekId === weekId)
          .map((g) => ({ ...g, ...withVersion(g) })),
      });
    },
  );

  server.registerTool(
    "list_planning_resources",
    {
      description: "List available recipe books, related recipes and reusable grocery templates.",
      annotations: read,
      inputSchema: {},
    },
    async () => {
      const { activeTeam, recipeBooks, recipeRelations, groceryTemplates } = await load();
      return result({ activeTeam, recipeBooks, recipeRelations, groceryTemplates });
    },
  );

  if (!writes) return server;

  server.registerTool(
    "get_edit_details",
    {
      description: "Get a record with its ID, version and timestamp before editing or deleting it.",
      annotations: read,
      inputSchema: { entityType: mobileEntityTypeSchema, id },
    },
    async ({ entityType, id }) => {
      const data = await load();
      const collection = records[entityType][1];
      const record = data[collection].find((r) => r.id === id);
      if (!record || ("readOnly" in record && record.readOnly))
        throw new Error("No editable household record found.");
      const version = data.versions.find((v) => v.entityType === entityType && v.entityId === id);
      return result({
        teamId: data.activeTeam.id,
        record,
        serverEntityId: id,
        baseVersion: version?.version ?? 0,
        baseUpdatedAt: record.updatedAt ?? null,
      });
    },
  );

  async function save({
    teamId,
    entityType,
    payload,
    update,
    remove = false,
  }: {
    remove?: boolean;
    teamId: string;
    entityType: MobileEntityType;
    payload: object;
    update?: { serverEntityId: string; baseVersion: number; baseUpdatedAt: string | null };
  }) {
    const mutationId = crypto.randomUUID();
    const mutation = {
      mutationId,
      entityType,
      payload,
      ...(update
        ? { operation: remove ? "delete" : "update", ...update }
        : { operation: "create", clientEntityId: crypto.randomUUID() }),
    };
    const body = { expectedTeamId: teamId, client: "rune", mutations: [mutation] };
    // Validate without sending normalized Dates or server-computed defaults.
    mobileSyncRequestSchema.parse(body);
    const schema = schemas[entityType];
    (update ? schema.partial() : schema).strict().parse(payload);
    const response = sync.parse(await api(body));
    if (response.conflicts.length) throw new Error("Edit conflict. Refresh the record before retrying.");
    const receipt = response.acknowledged.find((a) => a.mutationId === mutationId);
    if (!receipt) throw new Error("No acknowledgement. Check the workspace before retrying.");
    return result({ entityType, id: receipt.serverEntityId, version: receipt.version });
  }

  server.registerTool(
    "create_recipe",
    {
      description: "Create a private household recipe.",
      annotations: write,
      inputSchema: {
        ...target,
        ...schemas.recipe.omit({ visibility: true, lastMadeDate: true, mealsEatenCount: true }).shape,
        recipeLink: z
          .string()
          .url()
          .max(1000)
          .regex(/^https?:\/\//i)
          .optional(),
      },
    },
    ({ teamId, ...fields }) =>
      save({ teamId, entityType: "recipe", payload: { ...fields, visibility: "private" } }),
  );

  server.registerTool(
    "create_week",
    {
      description: "Create an upcoming planning week.",
      annotations: write,
      inputSchema: {
        ...target,
        ...schemas.week.omit({ status: true }).shape,
        startDate: z.string().date(),
        endDate: z.string().date(),
      },
    },
    async ({ teamId, ...fields }) => {
      if (fields.endDate < fields.startDate) throw new Error("End date precedes start date.");
      return save({
        teamId,
        entityType: "week",
        payload: {
          ...fields,
          startDate: localNoon(fields.startDate),
          endDate: localNoon(fields.endDate),
          status: "upcoming",
        },
      });
    },
  );

  server.registerTool(
    "schedule_meal",
    {
      description: "Add one household recipe to a week. Groceries and side dishes are separate.",
      annotations: write,
      inputSchema: {
        ...target,
        ...schemas.weekRecipe.shape,
        weekId: id,
        recipeId: id,
        scheduledDate: z.string().date().optional(),
      },
    },
    ({ teamId, scheduledDate, ...fields }) =>
      save({
        teamId,
        entityType: "weekRecipe",
        payload: scheduledDate ? { ...fields, scheduledDate: localNoon(scheduledDate) } : fields,
      }),
  );

  server.registerTool(
    "add_grocery",
    {
      description: "Add one item to a week's grocery list.",
      annotations: write,
      inputSchema: {
        ...target,
        ...schemas.groceryItem.shape,
        weekId: id,
      },
    },
    ({ teamId, ...payload }) => save({ teamId, entityType: "groceryItem", payload }),
  );

  server.registerTool(
    "set_grocery_checked",
    {
      description: "Check or uncheck a grocery item using its ID and revision from get_week.",
      annotations: write,
      inputSchema: {
        ...target,
        ...revision,
        serverEntityId: id,
        checked: schemas.groceryItem.shape.checked.unwrap(),
      },
    },
    ({ teamId, checked, ...update }) =>
      save({ teamId, entityType: "groceryItem", payload: { checked }, update }),
  );

  server.registerTool(
    "set_meal_made",
    {
      description: "Mark a scheduled meal made or unmade using the meal entry ID and revision from get_week.",
      annotations: write,
      inputSchema: {
        ...target,
        ...revision,
        serverEntityId: id,
        made: schemas.weekRecipe.shape.made.unwrap(),
      },
    },
    ({ teamId, made, ...update }) => save({ teamId, entityType: "weekRecipe", payload: { made }, update }),
  );
  server.registerTool(
    "create_recipe_book",
    {
      description: "Add a recipe book to the household.",
      annotations: write,
      inputSchema: { ...target, ...schemas.recipeBook.shape },
    },
    ({ teamId, ...payload }) => save({ teamId, entityType: "recipeBook", payload }),
  );

  server.registerTool(
    "link_recipes",
    {
      description: "Link a household recipe to a related recipe, such as a side dish.",
      annotations: write,
      inputSchema: { ...target, ...schemas.recipeRelation.shape },
    },
    ({ teamId, ...payload }) => save({ teamId, entityType: "recipeRelation", payload }),
  );

  server.registerTool(
    "create_grocery_template",
    {
      description: "Save a reusable grocery list without changing the household default.",
      annotations: write,
      inputSchema: { ...target, ...schemas.groceryTemplate.omit({ isDefault: true }).shape },
    },
    ({ teamId, ...payload }) => save({ teamId, entityType: "groceryTemplate", payload }),
  );
  registerAppTools({ server, api, save });
  return server;
}
