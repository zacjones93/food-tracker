"use client";

import { useEffect, useState } from "react";
import Link from "next/link";
import type { Route } from "next";
import { addDays, format } from "date-fns";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import {
  ArrowRight,
  Calendar,
  CheckCircle2,
  Clock,
  Plus,
  ShoppingCart,
} from "@/components/ui/themed-icons";
import {
  buildTodayPlan,
  parseDateKey,
  toLocalDateKey,
  type PlanWeek,
  type PlannedMeal,
  type PrepTask,
} from "@/lib/meal-plan-today";

interface TodayPlanProps {
  weeks: PlanWeek[];
}

/**
 * Leads the meal plan with what to cook today and what to prep next.
 * "Today" is the viewer's local day, so it is resolved in the browser.
 */
export function TodayPlan({ weeks }: TodayPlanProps) {
  const [todayKey, setTodayKey] = useState<string | null>(null);

  useEffect(() => {
    let timer: number;
    function refreshDay() {
      const now = new Date();
      setTodayKey(toLocalDateKey(now));
      const midnight = new Date(now);
      midnight.setHours(24, 0, 0, 0);
      window.clearTimeout(timer);
      timer = window.setTimeout(refreshDay, midnight.getTime() - now.getTime());
    }
    refreshDay();
    document.addEventListener("visibilitychange", refreshDay);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", refreshDay);
    };
  }, []);

  if (!todayKey) return <TodayPlanSkeleton />;

  if (weeks.length === 0) return <FirstWeekEmptyState />;

  const plan = buildTodayPlan({ weeks, todayKey });
  const today = parseDateKey(todayKey);
  const tomorrowKey = toLocalDateKey(addDays(today, 1));

  return (
    <section aria-labelledby="today-heading" className="space-y-6">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <p className="text-sm font-semibold text-mystic-600 dark:text-cream-300">
            {format(today, "EEEE, MMMM d")}
          </p>
          <h2
            id="today-heading"
            className="font-heading text-2xl text-mystic-900 dark:text-cream-100"
          >
            Today
          </h2>
        </div>
        {plan.focusWeek ? (
          <Button asChild variant="ghost" size="sm" className="min-h-11">
            <Link href={`/groceries?week=${plan.focusWeek.id}` as Route}>
              <ShoppingCart className="mr-2 h-4 w-4" />
              Groceries
            </Link>
          </Button>
        ) : null}
      </div>

      {plan.todayMeals.length > 0 ? (
        <ul className="space-y-2">
          {plan.todayMeals.map((meal) => (
            <li key={meal.weekRecipe.id}>
              <MealRow meal={meal} />
            </li>
          ))}
        </ul>
      ) : (
        <NothingTodayState
          nextMeal={plan.nextMeal}
          focusWeek={plan.focusWeek}
          tomorrowKey={tomorrowKey}
        />
      )}

      {plan.prepTasks.length > 0 ? (
        <div className="space-y-2">
          <h3 className="text-sm font-semibold uppercase tracking-wide text-mystic-700 dark:text-cream-300">
            Prep ahead
          </h3>
          <ul className="space-y-2">
            {plan.prepTasks.map((task) => (
              <li key={task.weekRecipe.id}>
                <PrepRow task={task} todayKey={todayKey} tomorrowKey={tomorrowKey} />
              </li>
            ))}
          </ul>
        </div>
      ) : null}
    </section>
  );
}

function MealRow({ meal }: { meal: PlannedMeal }) {
  const { recipe, made } = meal.weekRecipe;

  return (
    <Link
      href={`/recipes/${recipe.id}` as Route}
      className="group flex min-h-16 items-center gap-4 rounded-xl border border-cream-200 bg-background px-4 py-3 transition-colors hover:border-mystic-300 hover:bg-mystic-50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring dark:border-mystic-800 dark:hover:bg-mystic-800"
    >
      <span className="text-3xl" aria-hidden="true">
        {recipe.emoji || "🍽️"}
      </span>
      <span className="min-w-0 flex-1">
        <span className="block truncate text-lg font-semibold text-mystic-900 dark:text-cream-100">
          {recipe.name}
        </span>
        <span className="block truncate text-sm text-mystic-700 dark:text-cream-200">
          {made ? (
            <span className="inline-flex items-center gap-1">
              <CheckCircle2 className="h-4 w-4" />
              Cooked
            </span>
          ) : (
            `From ${meal.week.name}`
          )}
        </span>
      </span>
      <span className="inline-flex shrink-0 items-center gap-1 text-sm font-semibold text-mystic-700 group-hover:underline dark:text-cream-200">
        {made ? "View" : "Cook"}
        <ArrowRight className="h-4 w-4" />
      </span>
    </Link>
  );
}

function PrepRow({
  task,
  todayKey,
  tomorrowKey,
}: {
  task: PrepTask;
  todayKey: string;
  tomorrowKey: string;
}) {
  const { recipe } = task.weekRecipe;
  const forMeal = task.forMeal
    ? `For ${task.forMeal.name}${
        task.forMeal.dateKey
          ? ` · ${dayLabel({ dateKey: task.forMeal.dateKey, todayKey, tomorrowKey })}`
          : ""
      }`
    : `From ${task.week.name}`;

  return (
    <Link
      href={`/recipes/${recipe.id}` as Route}
      className="flex min-h-12 items-center gap-3 rounded-lg border border-cream-200 bg-background px-3 py-2 text-sm transition-colors hover:bg-mystic-50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring dark:border-mystic-800 dark:hover:bg-mystic-800"
    >
      <Clock className="h-5 w-5 shrink-0 text-mystic-600 dark:text-cream-300" />
      <span className="min-w-0 flex-1">
        <span className="block truncate font-medium text-mystic-900 dark:text-cream-100">
          {recipe.emoji ? `${recipe.emoji} ` : ""}
          {recipe.name}
        </span>
        <span className="block truncate text-mystic-700 dark:text-cream-200">{forMeal}</span>
      </span>
      <span className="shrink-0 rounded-full bg-cream-100 px-2 py-0.5 text-xs font-semibold text-mystic-800 dark:bg-mystic-800 dark:text-cream-200">
        {dayLabel({ dateKey: task.dateKey, todayKey, tomorrowKey })}
      </span>
    </Link>
  );
}

function NothingTodayState({
  nextMeal,
  focusWeek,
  tomorrowKey,
}: {
  nextMeal: PlannedMeal | null;
  focusWeek: { id: string; name: string } | null;
  tomorrowKey: string;
}) {
  return (
    <div className="flex flex-col gap-3 rounded-xl border border-dashed border-cream-300 bg-cream-50 p-5 dark:border-mystic-700 dark:bg-mystic-900/40">
      <p className="font-semibold text-mystic-900 dark:text-cream-100">
        Nothing is scheduled for today.
      </p>
      {nextMeal ? (
        <p className="text-sm text-mystic-700 dark:text-cream-200">
          Next up:{" "}
          <Link
            href={`/recipes/${nextMeal.weekRecipe.recipe.id}` as Route}
            className="font-semibold underline-offset-4 hover:underline"
          >
            {nextMeal.weekRecipe.recipe.name}
          </Link>{" "}
          {nextMeal.dateKey === tomorrowKey
            ? "tomorrow"
            : `on ${format(parseDateKey(nextMeal.dateKey), "EEEE, MMM d")}`}
          .
        </p>
      ) : null}
      <div className="flex flex-wrap gap-2">
        {focusWeek ? (
          <Button asChild size="sm" className="min-h-11">
            <Link href={`/schedule/${focusWeek.id}` as Route}>
              <Calendar className="mr-2 h-4 w-4" />
              Plan today in {focusWeek.name}
            </Link>
          </Button>
        ) : (
          <Button asChild size="sm" className="min-h-11">
            <Link href="/schedule/create">
              <Plus className="mr-2 h-4 w-4" />
              Plan this week
            </Link>
          </Button>
        )}
      </div>
    </div>
  );
}

function FirstWeekEmptyState() {
  return (
    <section className="flex flex-col items-start gap-3 rounded-xl border border-dashed border-cream-300 bg-cream-50 p-6 dark:border-mystic-700 dark:bg-mystic-900/40">
      <h2 className="font-heading text-2xl text-mystic-900 dark:text-cream-100">
        Plan your first week
      </h2>
      <p className="text-sm text-mystic-700 dark:text-cream-200">
        Pick a few recipes for the week. Today&apos;s meals, prep reminders, and a
        ready-to-shop grocery list will show up here.
      </p>
      <Button asChild className="min-h-11">
        <Link href="/schedule/create">
          <Plus className="mr-2 h-4 w-4" />
          New week
        </Link>
      </Button>
    </section>
  );
}

function TodayPlanSkeleton() {
  return (
    <div className="space-y-3" role="status" aria-label="Loading today's meals">
      <Skeleton className="h-5 w-40" />
      <Skeleton className="h-8 w-24" />
      <Skeleton className="h-16 w-full" />
      <Skeleton className="h-16 w-full" />
    </div>
  );
}

function dayLabel({
  dateKey,
  todayKey,
  tomorrowKey,
}: {
  dateKey: string;
  todayKey: string;
  tomorrowKey: string;
}) {
  if (dateKey === todayKey) return "Today";
  if (dateKey === tomorrowKey) return "Tomorrow";
  const date = parseDateKey(dateKey);
  const withinAWeek = date < addDays(parseDateKey(todayKey), 7);
  return format(date, withinAWeek ? "EEE" : "EEE, MMM d");
}
