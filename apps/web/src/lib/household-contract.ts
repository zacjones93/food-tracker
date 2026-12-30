import { z } from "zod";

const role = z.enum(["admin", "member", "guest"]);
export const id = z.string().min(1).max(255);
const name = z.string().trim().min(2).max(255);
const description = z.string().trim().max(1000);
const intent = z.string().min(32).max(500);
export const command = z.discriminatedUnion("action", [
  z.object({
    action: z.literal("create"),
    name,
    description,
    slug: z
      .string()
      .min(2)
      .max(255)
      .regex(/^[a-z0-9]+(-[a-z0-9]+)*$/),
  }),
  z.object({ action: z.literal("edit"), name, description }),
  z.object({ action: z.literal("default") }),
  z.object({ action: z.literal("invite"), email: z.string().trim().email().toLowerCase(), roleId: role }),
  z.object({ action: z.literal("cancel"), inviteId: id }),
  z.object({ action: z.literal("accept"), inviteId: id }),
  z.object({ action: z.literal("decline"), inviteId: id }),
  z.object({ action: z.literal("role"), membershipId: id, roleId: role.or(z.literal("owner")) }),
  z.object({ action: z.literal("remove"), membershipId: id }),
  z.object({ action: z.literal("catalog"), recipeVisibilityMode: z.enum(["all", "team_only"]) }),
  z.object({
    action: z.literal("sharing"),
    defaultRecipeVisibility: z.enum(["private", "unlisted", "public"]),
  }),
  z.object({ action: z.literal("ingredients"), autoAddIngredientsToGrocery: z.boolean() }),
  z.object({
    action: z.literal("assistant"),
    aiEnabled: z.boolean(),
    aiMonthlyBudgetUsd: z.string().regex(/^\d{1,8}(\.\d{1,4})?$/),
    aiMaxTokensPerRequest: z.number().int().positive().max(2147483647),
    aiMaxRequestsPerDay: z.number().int().positive().max(2147483647),
  }),
  z.object({ action: z.literal("disconnect"), layer: z.enum(["account", "team"]) }),
  z.object({ action: z.literal("review"), intent }),
  z.object({ action: z.literal("approve"), intent }),
]);
