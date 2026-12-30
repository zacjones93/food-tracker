import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import ts from "typescript";
import { actions } from "../../web/src/lib/mcp-actions";

// Several UI actions share a tool. An additional server action needs an explicit
// mapping or a documented interactive boundary before it ships.
export const coverage: Record<string, string> = {
  list_weeks: "getWeeks getCurrentAndUpcomingWeeks getAvailableWeeksForTransfer",
  get_week: "getWeekById getShoppingList",
  search_recipes: "getRecipes getRecipeMetadata",
  get_recipe: "getRecipeById",
  list_planning_resources:
    "getRecipeBookById getRecipeBooks getRecipeRelations getGroceryListTemplateById getGroceryListTemplates",
  get_household:
    "getMyPendingInvitations getMyTeamsPendingInvitations getTeamInvitations getTeamMembers getTeamSettings",
  create_recipe: "createRecipe",
  update_recipe: "updateRecipe",
  delete_recipe: "deleteRecipe",
  create_recipe_book: "createRecipeBook",
  update_recipe_book: "updateRecipeBook",
  delete_recipe_book: "deleteRecipeBook",
  link_recipes: "addRecipeRelation",
  delete_recipe_relation: "removeRecipeRelation",
  reorder_recipe_relations: "reorderRecipeRelations",
  create_week: "createWeek",
  update_week: "updateWeek",
  delete_week: "deleteWeek",
  plan_meal: "addRecipeToWeek",
  update_scheduled_meal: "updateWeekRecipeScheduledDate",
  delete_scheduled_meal: "removeRecipeFromWeek",
  set_meal_made: "toggleWeekRecipeMade",
  reorder_meals: "reorderWeekRecipes",
  add_grocery: "createGroceryItem",
  update_grocery_item: "updateGroceryItem",
  delete_grocery_item: "deleteGroceryItem",
  set_grocery_checked: "toggleGroceryItem",
  organize_groceries: "bulkUpdateGroceryItems",
  reorder_groceries: "reorderGroceryItems",
  transfer_groceries: "transferGroceryItems",
  create_grocery_template: "createGroceryListTemplate",
  update_grocery_template: "updateGroceryListTemplate",
  delete_grocery_template: "deleteGroceryListTemplate",
  apply_grocery_template: "applyTemplateToWeek",
  get_shared_recipe: "getPublicRecipeById",
  get_preparation_options: "getSchedulePreparationOptions",
  get_weeks_for_recipe: "getWeeksForRecipe",
  increment_meals_eaten: "incrementMealsEaten",
  get_meal_stats: "getMealStats",
  get_ai_usage: "getUsageAnalytics",
  list_chats: "getChatHistory",
  create_chat: "createChat",
  rename_chat: "updateChatTitle",
  delete_chat: "deleteChat",
  list_households: "getUserTeams",
  switch_household: "switchTeam",
  create_household: "createTeam",
  edit_household: "updateTeam",
  set_default_household: "setDefaultTeam",
  invite_member: "createTeamInvite",
  accept_invitation: "acceptTeamInvite acceptTeamInviteById",
  decline_invitation: "declineTeamInvite",
  cancel_invitation: "cancelTeamInvite",
  change_member_role: "changeMemberRole",
  remove_member: "removeTeamMember",
  set_ai_settings: "updateAiSettings",
  set_auto_add_ingredients: "updateAutoAddIngredients",
  set_default_recipe_visibility: "updateDefaultRecipeVisibility",
  set_recipe_catalog: "updateRecipeVisibilityMode",
  approve_dial_connection: "approveDialConnection",
  disconnect_dial: "disconnectDial",
  sign_out: "signOut",
  update_profile: "updateUserProfile",
  list_sessions: "getSessions",
  revoke_session: "deleteSession",
  // The account tools hand off to first-party pages for payment and authentication.
  get_account: "createBillingPortal createSubscriptionCheckout",
  get_account_deletion_preview: "deleteAccount",
};

test("dashboard, settings and shared server actions have an MCP mapping", () => {
  const root = "../web/src";
  const mapped = new Set(
    Object.values(coverage).flatMap((group) => group.split(" ").map((name) => name + "Action")),
  );
  const discovered = new Set<string>();
  for (const dir of ["actions", "app/(dashboard)", "app/(settings)"]) {
    const base = join(root, dir);
    for (const file of readdirSync(base, { recursive: true, encoding: "utf8" })) {
      if (!file.endsWith(".ts")) continue;
      const source = ts.createSourceFile(
        file,
        readFileSync(join(base, file), "utf8"),
        ts.ScriptTarget.Latest,
      );
      for (const node of source.statements) {
        if (
          !ts.canHaveModifiers(node) ||
          !ts.getModifiers(node)?.some((m) => m.kind === ts.SyntaxKind.ExportKeyword)
        )
          continue;
        const names = ts.isVariableStatement(node)
          ? node.declarationList.declarations.map((d) => d.name)
          : ts.isFunctionDeclaration(node)
            ? [node.name]
            : [];
        for (const name of names)
          if (name && ts.isIdentifier(name) && name.text.endsWith("Action")) discovered.add(name.text);
      }
    }
  }
  assert.deepEqual(discovered, mapped);
  const route = readFileSync(join(root, "app/api/mobile/actions/route.ts"), "utf8");
  for (const name of Object.keys(actions)) assert.ok(route.includes('case "' + name + '"'), name);
});
