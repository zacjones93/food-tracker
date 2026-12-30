import { z } from "zod";
import { command, id } from "./household-contract";
import { reorderWeekRecipesSchema } from "../schemas/week.schema";
import {
  transferGroceryItemsSchema,
  reorderGroceryItemsSchema,
  bulkUpdateGroceryItemsSchema,
} from "../schemas/grocery-item.schema";
import { applyTemplateToWeekSchema } from "../schemas/grocery-template.schema";
import { userSettingsSchema } from "../schemas/settings.schema";

const title = z.string().trim().min(1).max(80);
const date = z.string().date();
const empty = z.object({});
export const actions = {
  get_shared_recipe: z.object({ id }),
  get_weeks_for_recipe: z.object({ recipeId: id }),
  reorder_meals: reorderWeekRecipesSchema,
  reorder_groceries: reorderGroceryItemsSchema,
  organize_groceries: bulkUpdateGroceryItemsSchema,
  reorder_recipe_relations: z.object({ mainRecipeId: id, relationIds: z.array(id) }),
  get_household: empty,
  get_account: empty,
  get_meal_stats: empty,
  get_ai_usage: z.object({ period: z.enum(["day", "week", "month", "all"]) }),
  get_preparation_options: z.object({ recipeId: id }),
  plan_meal: z.object({
    weekId: id,
    recipeId: id,
    scheduledDate: date.optional(),
    order: z.number().int().nonnegative().optional(),
    preparations: z
      .array(z.object({ recipeRelationId: id, recipeId: id, scheduledDate: date.nullable() }))
      .optional(),
  }),
  apply_grocery_template: applyTemplateToWeekSchema,
  transfer_groceries: transferGroceryItemsSchema,
  increment_meals_eaten: z.object({ id }),
  update_profile: userSettingsSchema,
  list_sessions: empty,
  revoke_session: z.object({ id }),
  list_chats: empty,
  read_chat: z.object({ chatId: id }),
  create_chat: z.object({ title }),
  rename_chat: z.object({ chatId: id, title }),
  delete_chat: z.object({ chatId: id }),
  ask_ladle: z.object({ chatId: id, message: z.string().trim().min(1).max(16000) }),
  get_account_deletion_preview: empty,
  list_households: empty,
  switch_household: z.object({ targetTeamId: id }),
  sign_out: empty,
  household: command,
};
export type Action = keyof typeof actions;
export type AppAction = { [K in Action]: { action: K; input: z.infer<(typeof actions)[K]> } }[Action];

export const descriptions: Record<Exclude<Action, "household">, string> = {
  get_shared_recipe: "Get a public or unlisted recipe using the ID from its shared link.",
  get_weeks_for_recipe: "List the meal plan weeks containing a recipe.",
  reorder_meals: "Order the scheduled meals of a week by their entry IDs.",
  reorder_groceries: "Order groceries by item ID within one week.",
  organize_groceries: "Set the categories and order of several groceries in one week.",
  reorder_recipe_relations: "Order the linked recipes of one recipe by relation ID.",
  get_household:
    "Read household preferences, member roles, received and sent invitations, and Dial connection.",
  get_account:
    "Read your profile, permissions, plan limits and private settings links for password, billing and account deletion.",
  get_meal_stats: "Get meal statistics, cooking history and trends from the app.",
  get_ai_usage: "Get assistant usage and costs for a period.",
  get_preparation_options: "Find linked recipes to prepare before a meal.",
  plan_meal:
    "Schedule a recipe with optional preparations and automatic groceries according to household settings. Use this for normal scheduling.",
  apply_grocery_template: "Add items from a reusable list to a week.",
  transfer_groceries: "Copy selected items from one week to another as unchecked groceries.",
  increment_meals_eaten: "Count one additional meal for a recipe.",
  update_profile: "Update your first and last name.",
  list_sessions: "List active sign-ins and session IDs.",
  revoke_session: "Sign out one other device, or use id 'others' to revoke all other sessions.",
  list_chats: "List your recent Ladle assistant conversations.",
  read_chat: "Read your Ladle assistant conversation.",
  create_chat: "Start a new Ladle assistant conversation.",
  rename_chat: "Rename your Ladle assistant conversation.",
  delete_chat: "Permanently delete your Ladle assistant conversation.",
  ask_ladle:
    "Start a background run in an existing Ladle chat. Uses household AI budget. Use read_chat for the reply and do not resend while waiting. Review pending approvals in the app.",
  get_account_deletion_preview:
    "Review account deletion impact and ownership requirements. Complete deletion privately in account settings.",
  list_households: "List your memberships. Other households require a separate connection approval.",
  switch_household:
    "Switch your active session to another household. Reconnect the assistant to grant access to it.",
  sign_out: "Sign out the connected session, ending this assistant's access.",
};
export const householdTools: Record<z.infer<typeof command>["action"], string> = {
  create: "create_household",
  edit: "edit_household",
  default: "set_default_household",
  invite: "invite_member",
  cancel: "cancel_invitation",
  accept: "accept_invitation",
  decline: "decline_invitation",
  role: "change_member_role",
  remove: "remove_member",
  catalog: "set_recipe_catalog",
  sharing: "set_default_recipe_visibility",
  ingredients: "set_auto_add_ingredients",
  assistant: "set_ai_settings",
  disconnect: "disconnect_dial",
  review: "review_dial_connection",
  approve: "approve_dial_connection",
};
