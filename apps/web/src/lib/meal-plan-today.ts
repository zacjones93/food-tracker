import { scheduleDateKey } from "./schedule-date";

export interface PlanRecipe {
  id: string;
  name: string;
  emoji: string | null;
}

export interface PlanWeekRecipe {
  id: string;
  made: boolean;
  order: number | null;
  scheduledDate: Date | string | null;
  scheduledForWeekRecipeId: string | null;
  recipe: PlanRecipe;
}

export interface PlanWeek {
  id: string;
  name: string;
  emoji: string | null;
  status: string;
  recipes: PlanWeekRecipe[];
}

export interface PlannedMeal {
  weekRecipe: PlanWeekRecipe;
  week: Pick<PlanWeek, "id" | "name" | "emoji">;
  dateKey: string;
}

export interface PrepTask extends PlannedMeal {
  forMeal: { name: string; dateKey: string | null } | null;
}

export interface TodayPlan {
  todayMeals: PlannedMeal[];
  prepTasks: PrepTask[];
  nextMeal: PlannedMeal | null;
  focusWeek: Pick<PlanWeek, "id" | "name" | "emoji"> | null;
}

/** Calendar day of a date in the viewer's local time zone, as YYYY-MM-DD. */
export function toLocalDateKey(date: Date | string): string {
  const value = date instanceof Date ? date : new Date(date);
  const month = String(value.getMonth() + 1).padStart(2, "0");
  const day = String(value.getDate()).padStart(2, "0");
  return `${value.getFullYear()}-${month}-${day}`;
}

export function parseDateKey(dateKey: string): Date {
  const [year, month, day] = dateKey.split("-").map(Number);
  return new Date(year, month - 1, day);
}

/**
 * Picks what a household needs right now from its weeks: the meals scheduled
 * for today, the prep still to do from today on, and what comes next when
 * today is empty. Dates are compared as local calendar days.
 */
export function buildTodayPlan({
  weeks,
  todayKey,
  prepLimit = 5,
}: {
  weeks: PlanWeek[];
  todayKey: string;
  prepLimit?: number;
}): TodayPlan {
  const scheduled: Array<PlannedMeal & { isPrep: boolean }> = [];
  const weekRecipesById = new Map<string, PlanWeekRecipe>();

  for (const week of weeks) {
    for (const weekRecipe of week.recipes) {
      weekRecipesById.set(weekRecipe.id, weekRecipe);
      if (!weekRecipe.scheduledDate) continue;
      scheduled.push({
        weekRecipe,
        week: { id: week.id, name: week.name, emoji: week.emoji },
        dateKey: scheduleDateKey(weekRecipe.scheduledDate),
        isPrep: Boolean(weekRecipe.scheduledForWeekRecipeId),
      });
    }
  }

  scheduled.sort((left, right) =>
    left.dateKey === right.dateKey
      ? (left.weekRecipe.order ?? 0) - (right.weekRecipe.order ?? 0)
      : left.dateKey.localeCompare(right.dateKey),
  );

  const meals = scheduled.filter((entry) => !entry.isPrep);
  const todayMeals = meals
    .filter((entry) => entry.dateKey === todayKey)
    .map(stripPrepFlag);
  const nextMealEntry = meals.find(
    (entry) => entry.dateKey > todayKey && !entry.weekRecipe.made,
  );

  const prepTasks = scheduled
    .filter(
      (entry) =>
        entry.isPrep && !entry.weekRecipe.made && entry.dateKey >= todayKey,
    )
    .slice(0, prepLimit)
    .map((entry): PrepTask => {
      const parent = entry.weekRecipe.scheduledForWeekRecipeId
        ? weekRecipesById.get(entry.weekRecipe.scheduledForWeekRecipeId)
        : undefined;
      return {
        ...stripPrepFlag(entry),
        forMeal: parent
          ? {
              name: parent.recipe.name,
              dateKey: parent.scheduledDate
                ? scheduleDateKey(parent.scheduledDate)
                : null,
            }
          : null,
      };
    });

  const focusWeek =
    todayMeals[0]?.week ??
    pickWeekSummary(weeks.find((week) => week.status === "current")) ??
    pickWeekSummary(weeks.find((week) => week.status === "upcoming"));

  return {
    todayMeals,
    prepTasks,
    nextMeal: nextMealEntry ? stripPrepFlag(nextMealEntry) : null,
    focusWeek: focusWeek ?? null,
  };
}

function stripPrepFlag({
  weekRecipe,
  week,
  dateKey,
}: PlannedMeal & { isPrep: boolean }): PlannedMeal {
  return { weekRecipe, week, dateKey };
}

function pickWeekSummary(week: PlanWeek | undefined) {
  return week ? { id: week.id, name: week.name, emoji: week.emoji } : undefined;
}
