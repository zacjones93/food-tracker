import assert from "node:assert/strict";
import test from "node:test";
import { buildTodayPlan, parseDateKey, toLocalDateKey, type PlanWeek } from "./meal-plan-today";

const day = (date: number) => new Date(Date.UTC(2026, 11, date, 12));
const recipe = (id: string, name = id) => ({ id: `r_${id}`, name, emoji: null });

const weeks: PlanWeek[] = [
  {
    id: "wk_current",
    name: "Dec 13 - 19",
    emoji: "🎄",
    status: "current",
    recipes: [
      { id: "tacos", made: false, order: 2, scheduledDate: day(18), scheduledForWeekRecipeId: null, recipe: recipe("tacos", "Tacos") },
      { id: "oats", made: true, order: 1, scheduledDate: day(18), scheduledForWeekRecipeId: null, recipe: recipe("oats", "Oats") },
      { id: "roast", made: false, order: 3, scheduledDate: day(19), scheduledForWeekRecipeId: null, recipe: recipe("roast", "Roast") },
      { id: "brine", made: false, order: 4, scheduledDate: day(18), scheduledForWeekRecipeId: "roast", recipe: recipe("brine", "Brine") },
      { id: "stale-prep", made: false, order: 5, scheduledDate: day(16), scheduledForWeekRecipeId: "roast", recipe: recipe("stale") },
      { id: "done-prep", made: true, order: 6, scheduledDate: day(19), scheduledForWeekRecipeId: "roast", recipe: recipe("done") },
      { id: "unscheduled", made: false, order: 7, scheduledDate: null, scheduledForWeekRecipeId: null, recipe: recipe("loose") },
    ],
  },
  {
    id: "wk_next",
    name: "Dec 20 - 26",
    emoji: null,
    status: "upcoming",
    recipes: [
      { id: "dough", made: false, order: 0, scheduledDate: day(21), scheduledForWeekRecipeId: "pizza", recipe: recipe("dough", "Dough") },
      { id: "pizza", made: false, order: 1, scheduledDate: day(22), scheduledForWeekRecipeId: null, recipe: recipe("pizza", "Pizza") },
    ],
  },
];

test("date keys round-trip local calendar days", () => {
  assert.equal(toLocalDateKey(new Date(2026, 11, 18, 12)), "2026-12-18");
  assert.equal(toLocalDateKey(parseDateKey("2026-12-05")), "2026-12-05");
});

test("lists today's meals in schedule order, excluding prep", () => {
  const plan = buildTodayPlan({ weeks, todayKey: "2026-12-18" });
  assert.deepEqual(plan.todayMeals.map((meal) => meal.weekRecipe.id), ["oats", "tacos"]);
  assert.equal(plan.focusWeek?.id, "wk_current");
});

test("lists unfinished prep from today on, across weeks, with what it is for", () => {
  const plan = buildTodayPlan({ weeks, todayKey: "2026-12-18" });
  assert.deepEqual(plan.prepTasks.map((task) => task.weekRecipe.id), ["brine", "dough"]);
  assert.deepEqual(plan.prepTasks[0].forMeal, { name: "Roast", dateKey: "2026-12-19" });
  assert.deepEqual(plan.prepTasks[1].forMeal, { name: "Pizza", dateKey: "2026-12-22" });
  assert.equal(buildTodayPlan({ weeks, todayKey: "2026-12-18", prepLimit: 1 }).prepTasks.length, 1);
});

test("points at the next meal when today is empty", () => {
  const plan = buildTodayPlan({ weeks, todayKey: "2026-12-20" });
  assert.equal(plan.todayMeals.length, 0);
  assert.equal(plan.nextMeal?.weekRecipe.id, "pizza");
  assert.equal(plan.focusWeek?.id, "wk_current");
});

test("has nothing to show without weeks", () => {
  assert.deepEqual(buildTodayPlan({ weeks: [], todayKey: "2026-12-18" }), {
    todayMeals: [],
    prepTasks: [],
    nextMeal: null,
    focusWeek: null,
  });
});

test("a midnight UTC meal stays on the planned day", () => {
  const meal = { ...weeks[0].recipes[0], scheduledDate: "2026-12-18T00:00:00Z" };
  const plan = buildTodayPlan({
    weeks: [{ ...weeks[0], recipes: [meal] }],
    todayKey: "2026-12-18",
  });
  assert.equal(plan.todayMeals[0]?.weekRecipe.id, meal.id);
});
