import { Suspense } from "react";
import type { Route } from "next";
import Link from "next/link";
import { getShoppingListAction } from "../schedule/grocery-items.actions";
import { Button } from "@/components/ui/button";
import { Calendar, Pencil, Plus } from "@/components/ui/themed-icons";
import { ShoppingList } from "./_components/shopping-list";
import { ShoppingWeekSelect } from "./_components/shopping-week-select";
import { ShoppingListSkeleton } from "./_components/shopping-skeleton";

interface GroceriesPageProps {
  searchParams: Promise<{ week?: string | string[] }>;
}

export default async function GroceriesPage({ searchParams }: GroceriesPageProps) {
  const { week } = await searchParams;
  const requestedWeekId = Array.isArray(week) ? week[0] : week;

  return (
    <div className="mx-auto flex w-full max-w-2xl flex-col gap-6 p-4 sm:p-6">
      <Suspense key={requestedWeekId ?? "default"} fallback={<ShoppingListSkeleton />}>
        <GroceriesContent requestedWeekId={requestedWeekId} />
      </Suspense>
    </div>
  );
}

async function GroceriesContent({ requestedWeekId }: { requestedWeekId?: string }) {
  const [data, error] = await getShoppingListAction({ weekId: requestedWeekId });

  if (error || !data) {
    return (
      <EmptyState
        title="Groceries are unavailable"
        body="We couldn't load your shopping list. Check your connection and try again."
      />
    );
  }

  const { weeks, week, canEdit } = data;

  return (
    <>
      <header className="flex flex-col gap-3">
        <div className="flex items-start justify-between gap-3">
          <div>
            <h1 className="font-heading text-3xl text-mystic-900 dark:text-cream-100">
              Groceries
            </h1>
            <p className="text-sm text-mystic-700 dark:text-cream-200">
              {week && !canEdit ? "View-only shopping list" : week ? "Tap an item to put it in your cart." : "Shop from your weekly plan."}
            </p>
          </div>
          {week ? (
            <Button asChild variant="ghost" size="sm" className="min-h-11 shrink-0">
              <Link href={`/schedule/${week.id}#grocery-list` as Route}>
                <Pencil className="mr-2 h-4 w-4" />
                {canEdit ? "Edit list" : "View week"}
              </Link>
            </Button>
          ) : null}
        </div>
        {week && weeks.length === 1 ? <p className="font-medium">{week.name}</p> : null}
        {week && weeks.length > 1 ? (
          <ShoppingWeekSelect weeks={weeks} selectedWeekId={week.id} />
        ) : null}
      </header>

      {!week ? (
        <EmptyState
          title="No week to shop for"
          body={
            weeks.length === 0 && canEdit
              ? "Plan a week of meals and its ingredients will land here, ready for the store."
              : canEdit ? "Mark a week as current or upcoming to shop for it here." : "No current or upcoming weeks are available."
          }
          action={
            <Button asChild className="min-h-11">
              <Link href={(weeks.length === 0 && canEdit ? "/schedule/create" : "/schedule") as Route}>
                {weeks.length === 0 && canEdit ? (
                  <Plus className="mr-2 h-4 w-4" />
                ) : (
                  <Calendar className="mr-2 h-4 w-4" />
                )}
                {weeks.length === 0 && canEdit ? "Plan a week" : "Open the schedule"}
              </Link>
            </Button>
          }
        />
      ) : week.groceryItems.length === 0 ? (
        <EmptyState
          title={`Nothing on the list for ${week.name}`}
          body={canEdit ? "Add recipes to this week or add items by hand." : "Items will appear here when your household adds them."}
          action={canEdit && (
            <Button asChild className="min-h-11">
              <Link href={`/schedule/${week.id}#grocery-list` as Route}>
                <Plus className="mr-2 h-4 w-4" />
                Add groceries
              </Link>
            </Button>
          )}
        />
      ) : (
        <ShoppingList
          key={week.id}
          weekId={week.id}
          items={week.groceryItems}
          canEdit={canEdit}
        />
      )}
    </>
  );
}

function EmptyState({
  title,
  body,
  action,
}: {
  title: string;
  body: string;
  action?: React.ReactNode;
}) {
  return (
    <section className="flex flex-col items-start gap-3 rounded-xl border border-dashed border-cream-300 bg-cream-50 p-6 dark:border-mystic-700 dark:bg-mystic-900/40">
      <h2 className="text-lg font-semibold text-mystic-900 dark:text-cream-100">{title}</h2>
      <p className="text-sm text-mystic-700 dark:text-cream-200">{body}</p>
      {action}
    </section>
  );
}
