import type { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { z } from "zod";
import { actions, descriptions, householdTools, type Action } from "../../web/src/lib/mcp-actions";
import { mobilePayloadSchemas, type MobileEntityType } from "../../web/src/lib/mobile-sync-contract";

export function utcNoon(day: string) {
  return new Date(day + "T12:00:00Z").toISOString();
}

const id = z.string().min(1).max(255);
const teamId = id.describe("Active household ID from list_weeks");
const calendarDay = z.string().date().nullable().optional();
const editable = {
  ...mobilePayloadSchemas,
  recipe: mobilePayloadSchemas.recipe.extend({
    lastMadeDate: calendarDay,
    recipeLink: z
      .string()
      .url()
      .regex(/^https?:\/\//i)
      .max(1000)
      .nullish(),
  }),
  week: mobilePayloadSchemas.week.extend({ startDate: calendarDay, endDate: calendarDay }),
  weekRecipe: mobilePayloadSchemas.weekRecipe.extend({ scheduledDate: calendarDay }),
  groceryTemplate: mobilePayloadSchemas.groceryTemplate.omit({ isDefault: true }),
};
const editTarget = {
  teamId,
  serverEntityId: id,
  baseVersion: z.number().int().nonnegative(),
  baseUpdatedAt: z.string().datetime(),
};
export const records = {
  recipe: ["recipe", "recipes"],
  week: ["week", "weeks"],
  weekRecipe: ["scheduled_meal", "weekRecipes"],
  recipeBook: ["recipe_book", "recipeBooks"],
  groceryItem: ["grocery_item", "groceryItems"],
  groceryTemplate: ["grocery_template", "groceryTemplates"],
  recipeRelation: ["recipe_relation", "recipeRelations"],
} as const satisfies Record<MobileEntityType, readonly [string, string]>;

interface Registration {
  server: McpServer;
  api: (body?: object) => Promise<unknown>;
  save: (args: {
    entityType: MobileEntityType;
    teamId: string;
    payload: object;
    update: { serverEntityId: string; baseVersion: number; baseUpdatedAt: string };
    remove?: boolean;
  }) => Promise<{ content: { type: "text"; text: string }[] }>;
}

export function registerAppTools({ server, api, save }: Registration) {
  for (const entityType of Object.keys(records) as MobileEntityType[]) {
    const [name] = records[entityType];
    const changes: z.ZodRawShape = editable[entityType].partial().shape;
    server.registerTool(
      "update_" + name,
      {
        description:
          "Edit only the supplied fields. Use get_edit_details for the ID and revision. Dates are YYYY-MM-DD.",
        annotations: { readOnlyHint: false, destructiveHint: true, openWorldHint: false },
        inputSchema: { ...editTarget, changes: z.object(changes).strict() },
      },
      async ({ teamId, changes, ...update }) => {
        if (!Object.keys(changes).length) throw new Error("Supply at least one change.");
        const payload = { ...changes };
        for (const field of ["scheduledDate", "startDate", "endDate", "lastMadeDate"]) {
          if (typeof payload[field] === "string") payload[field] = utcNoon(payload[field]);
        }
        if (
          typeof payload.startDate === "string" &&
          typeof payload.endDate === "string" &&
          payload.startDate > payload.endDate
        )
          throw new Error("End date precedes start date.");
        return save({ entityType, teamId, payload, update });
      },
    );
    server.registerTool(
      "delete_" + name,
      {
        description:
          "Permanently remove this record and any dependent entries. Read get_edit_details first and confirm the target with the user.",
        annotations: { readOnlyHint: false, destructiveHint: true, openWorldHint: false },
        inputSchema: editTarget,
      },
      ({ teamId, ...update }) => save({ entityType, teamId, payload: {}, update, remove: true }),
    );
  }

  function register({
    name,
    description,
    shape,
    action,
    command,
  }: {
    name: string;
    description: string;
    shape: z.ZodRawShape;
    action: Action;
    command?: string;
  }) {
    const readOnly = /^(get_|list_|read_|review_)/.test(name);
    server.registerTool(
      name,
      {
        description,
        inputSchema: { ...shape, teamId },
        annotations: {
          readOnlyHint: readOnly,
          destructiveHint: !readOnly,
          openWorldHint: !!command || name === "ask_ladle",
        },
      },
      async ({ teamId, ...fields }) => {
        const input = actions[action].parse(command ? { ...fields, action: command } : fields);
        const value = await api({ expectedTeamId: teamId, action, input });
        return { content: [{ type: "text", text: JSON.stringify(value) }] };
      },
    );
  }
  for (const action of Object.keys(descriptions) as (keyof typeof descriptions)[]) {
    register({ name: action, action, description: descriptions[action], shape: actions[action].shape });
  }
  for (const schema of actions.household.options) {
    const { action, ...shape } = schema.shape;
    const command = action.value;
    const name = householdTools[command];
    register({
      name,
      action: "household",
      command,
      shape,
      description:
        name.replaceAll("_", " ") +
        ". Use get_household for current IDs and settings. Confirm membership or sharing changes with the user.",
    });
  }
}
