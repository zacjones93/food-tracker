import "server-only";

import { getDB } from "@/db";
import { recipesTable, teamSettingsTable, TEAM_PERMISSIONS } from "@/db/schema";
import { normalizeIngredients } from "@/utils/ingredient-helpers";
import { and, eq, ne } from "drizzle-orm";
import { getMobileWorkspace } from "./mobile-workspace";

// Keep the Swift snapshot team-only. Rune explicitly supports read-only public
// recipes, and needs the same list after an acknowledgement as on first load.
export async function getRuneWorkspace({ permissions, teamId }: {
  permissions: string[];
  teamId: string;
}) {
  const db = getDB();
  const [workspace, settings] = await Promise.all([
    getMobileWorkspace({ permissions, teamId }),
    db.query.teamSettingsTable.findFirst({
      columns: { aiEnabled: true, recipeVisibilityMode: true, autoAddIngredientsToGrocery: true, defaultRecipeVisibility: true },
      where: eq(teamSettingsTable.teamId, teamId),
    }),
  ]);
  const shared = permissions.includes(TEAM_PERMISSIONS.ACCESS_RECIPES) && settings?.recipeVisibilityMode !== "team_only"
    ? await db.query.recipesTable.findMany({
        columns: {
          id: true, name: true, emoji: true, tags: true, mealType: true, difficulty: true,
          visibility: true, recipeType: true, recipeLink: true, ingredients: true,
          recipeBody: true, createdAt: true, updatedAt: true, dialExternalId: true,
        },
        where: and(ne(recipesTable.teamId, teamId), eq(recipesTable.visibility, "public")),
      })
    : [];
  return {
    ...workspace,
    recipes: [...workspace.recipes, ...shared.map(recipe => ({
      ...recipe, ingredients: normalizeIngredients(recipe.ingredients), readOnly: true,
    }))],
    aiEnabled: settings?.aiEnabled ?? false,
    autoAddIngredientsToGrocery: settings?.autoAddIngredientsToGrocery ?? true,
    defaultRecipeVisibility: settings?.defaultRecipeVisibility ?? "public",
  };
}
