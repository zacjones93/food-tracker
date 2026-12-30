import "server-only";
import { z } from "zod";
import { and, eq, isNull, or } from "drizzle-orm";
import { actions, type AppAction } from "@/lib/mcp-actions";
import {
  assertMobileMutationOrigin,
  createMobileSessionDTO,
  mobileAPIErrorResponse,
  MobileAPIError,
  requireMobileSession,
} from "@/lib/mobile-auth";
import { getDB } from "@/db";
import { weekRecipesTable, weeksTable, groceryListTemplatesTable, TEAM_PERMISSIONS } from "@/db/schema";
import { getMealStatsAction } from "@/app/(dashboard)/meal-stats/meal-stats.actions";
import { getUsageAnalyticsAction } from "@/app/(dashboard)/ai-assistant/usage/usage.actions";
import {
  createChatAction,
  deleteChatAction,
  updateChatTitleAction,
  getChatHistoryAction,
} from "@/app/(dashboard)/ai-assistant/chat.actions";
import { reorderRecipeRelationsAction } from "@/app/(dashboard)/recipes/recipe-relations.actions";
import {
  reorderWeekRecipesAction,
  addRecipeToWeekAction,
  getSchedulePreparationOptionsAction,
} from "@/app/(dashboard)/schedule/weeks.actions";
import {
  transferGroceryItemsAction,
  reorderGroceryItemsAction,
  bulkUpdateGroceryItemsAction,
} from "@/app/(dashboard)/schedule/grocery-items.actions";
import { applyTemplateToWeekAction } from "@/app/(dashboard)/schedule/grocery-templates.actions";
import {
  incrementMealsEatenAction,
  getPublicRecipeByIdAction,
} from "@/app/(dashboard)/recipes/recipes.actions";
import * as household from "../household/route";
import * as account from "../account/route";
import * as sessions from "../account/sessions/route";
import { PATCH as switchTeam } from "../session/route";
import { POST as signOut } from "../auth/sign-out/route";
import { GET as readChat } from "../assistant/chats/[chatId]/route";
import { handleAssistantRequest } from "@/lib/assistant/proxy";
import { mobileMessagesToAgui } from "@/lib/assistant/mobile-protocol";

const envelope = z.object({ expectedTeamId: z.string().min(1), action: z.string(), input: z.unknown() });
function reply(data: unknown) {
  return Response.json(data, { headers: { "Cache-Control": "no-store" } });
}
async function run(action: PromiseLike<readonly [unknown, { code?: string } | null | undefined]>) {
  const [data, error] = await action;
  if (error)
    throw new MobileAPIError(
      error.code === "FORBIDDEN" ? 403 : 400,
      "Action rejected. Check permissions and input.",
    );
  return reply(data);
}

export async function POST(request: Request) {
  try {
    assertMobileMutationOrigin(request);
    const ctx = await requireMobileSession();
    const { teamId, permissions } = ctx;
    const body = envelope.parse(await request.json());
    if (teamId !== body.expectedTeamId) throw new MobileAPIError(409, "Active household changed.");
    if (!Object.hasOwn(actions, body.action)) throw new MobileAPIError(400, "Unknown action.");
    const action = body.action as keyof typeof actions;
    const cmd = { action, input: actions[action].parse(body.input) } as AppAction;
    function forward(input: unknown) {
      return new Request(request.url, {
        method: "POST",
        headers: { "Content-Type": "application/json", Origin: new URL(request.url).origin },
        body: JSON.stringify(input),
      });
    }
    switch (cmd.action) {
      case "get_household":
        return household.GET();
      case "household":
        return household.POST(forward({ ...cmd.input, expectedTeamId: teamId }));
      case "get_account": {
        const { user, entitlements } = await createMobileSessionDTO(ctx);
        return reply({
          user,
          permissions,
          entitlements,
          settings: "https://listtoladle.com/settings",
          billing: "https://listtoladle.com/settings/billing",
          account: "https://listtoladle.com/settings/account",
        });
      }
      case "list_households":
        return reply({ activeTeamId: teamId, teams: ctx.memberships });
      case "switch_household":
        return switchTeam(forward({ teamId: cmd.input.targetTeamId }));
      case "get_account_deletion_preview":
        return account.GET();
      case "update_profile":
        return account.PATCH(forward(cmd.input));
      case "list_sessions":
        return sessions.GET();
      case "revoke_session":
        return sessions.DELETE(forward(cmd.input));
      case "sign_out":
        return signOut(request);
      case "get_meal_stats":
        return await run(getMealStatsAction());
      case "get_ai_usage":
        return await run(getUsageAnalyticsAction(cmd.input));
      case "get_preparation_options":
        return await run(getSchedulePreparationOptionsAction(cmd.input));
      case "increment_meals_eaten":
        return await run(incrementMealsEatenAction(cmd.input));
      case "transfer_groceries":
        return await run(transferGroceryItemsAction(cmd.input));
      case "get_shared_recipe":
        return await run(getPublicRecipeByIdAction(cmd.input));
      case "get_weeks_for_recipe":
        if (!permissions.includes(TEAM_PERMISSIONS.ACCESS_SCHEDULES))
          throw new MobileAPIError(403, "Schedule access required.");
        return reply({
          weeks: await getDB()
            .selectDistinct({
              id: weeksTable.id,
              name: weeksTable.name,
              status: weeksTable.status,
              startDate: weeksTable.startDate,
              endDate: weeksTable.endDate,
            })
            .from(weeksTable)
            .innerJoin(weekRecipesTable, eq(weekRecipesTable.weekId, weeksTable.id))
            .where(and(eq(weeksTable.teamId, teamId), eq(weekRecipesTable.recipeId, cmd.input.recipeId)))
            .orderBy(weeksTable.startDate),
        });
      case "reorder_groceries":
        return await run(reorderGroceryItemsAction(cmd.input));
      case "organize_groceries":
        return await run(bulkUpdateGroceryItemsAction(cmd.input));
      case "reorder_recipe_relations":
        return await run(reorderRecipeRelationsAction(cmd.input));
      case "reorder_meals":
      case "apply_grocery_template":
      case "plan_meal": {
        const db = getDB();
        const week = await db.query.weeksTable.findFirst({
          where: and(eq(weeksTable.id, cmd.input.weekId), eq(weeksTable.teamId, teamId)),
          columns: { id: true },
        });
        if (!week) throw new MobileAPIError(404, "Week unavailable.");
        if (cmd.action === "reorder_meals") return await run(reorderWeekRecipesAction(cmd.input));
        if (cmd.action === "apply_grocery_template") {
          if (!permissions.includes(TEAM_PERMISSIONS.ACCESS_GROCERY_TEMPLATES))
            throw new MobileAPIError(403, "Template access required.");
          const template = await db.query.groceryListTemplatesTable.findFirst({
            where: and(
              eq(groceryListTemplatesTable.id, cmd.input.templateId),
              or(eq(groceryListTemplatesTable.teamId, teamId), isNull(groceryListTemplatesTable.teamId)),
            ),
            columns: { id: true },
          });
          if (!template) throw new MobileAPIError(404, "Template unavailable.");
          return await run(applyTemplateToWeekAction(cmd.input));
        }
        const { scheduledDate, preparations, ...meal } = cmd.input;
        return await run(
          addRecipeToWeekAction({
            ...meal,
            scheduledDate: scheduledDate ? new Date(scheduledDate + "T12:00:00Z") : undefined,
            preparations: preparations?.map((p) => ({
              ...p,
              scheduledDate: p.scheduledDate ? new Date(p.scheduledDate + "T12:00:00Z") : null,
            })),
          }),
        );
      }
      case "list_chats":
        return await run(getChatHistoryAction());
      case "create_chat":
        return await run(createChatAction({ ...cmd.input, id: crypto.randomUUID() }));
      case "rename_chat":
        return await run(updateChatTitleAction(cmd.input));
      case "delete_chat":
        return await run(deleteChatAction(cmd.input));
      case "read_chat":
        return readChat(request, { params: Promise.resolve(cmd.input) });
      case "ask_ladle": {
        const { chatId, message } = cmd.input;
        const history = await readChat(request, { params: Promise.resolve({ chatId }) });
        if (!history.ok) return history;
        const { messages } = z
          .object({
            messages: z.array(
              z.object({ role: z.enum(["user", "assistant"]), id: z.string(), text: z.string() }),
            ),
          })
          .parse(await history.json());
        // The assistant Worker owns the background run. Return its receipt
        // immediately so a slow completion cannot cause a duplicate submission.
        const runId = crypto.randomUUID();
        const response = await handleAssistantRequest(
          forward(
            mobileMessagesToAgui({
              chatId,
              runId,
              messages: [...messages, { role: "user" as const, id: crypto.randomUUID(), text: message }].map(
                ({ id, role, text }) => ({ id, role, parts: [{ type: "text", text }] }),
              ),
            }),
          ),
        );
        if (!response.ok) return new Response(null, { status: response.status });
        return reply({
          chatId,
          runId,
          accepted: true,
          next: "Use read_chat for the reply. Do not resubmit while waiting. Review approvals in List to Ladle.",
        });
      }
    }
  } catch (error) {
    return mobileAPIErrorResponse(error);
  }
}
