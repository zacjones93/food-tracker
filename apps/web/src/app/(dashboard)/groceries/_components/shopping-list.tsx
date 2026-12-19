"use client";

import { startTransition, useEffect, useOptimistic, useState } from "react";
import { useServerAction } from "zsa-react";
import { toast } from "sonner";
import { toggleGroceryItemAction } from "../../schedule/grocery-items.actions";
import { buildShoppingList, type ShoppingItem } from "@/lib/grocery-shopping";
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from "@/components/ui/collapsible";
import { ChevronDown, CheckIcon } from "@/components/ui/themed-icons";
import { cn } from "@/lib/utils";

interface ShoppingListProps {
  weekId: string;
  items: ShoppingItem[];
  canEdit: boolean;
}

export function ShoppingList({ weekId, items: initialItems, canEdit }: ShoppingListProps) {
  const [items, updateChecked] = useOptimistic(
    initialItems,
    (current, change: Pick<ShoppingItem, "id" | "checked">) =>
      current.map((entry) => entry.id === change.id ? { ...entry, checked: change.checked } : entry),
  );
  const [categoryOrder, setCategoryOrder] = useState<string[]>([]);
  const [isCartOpen, setIsCartOpen] = useState(false);
  const { execute: toggleItem } = useServerAction(toggleGroceryItemAction);

  // Shopping follows the aisle order the household set in the week editor.
  useEffect(() => {
    try {
      const stored = localStorage.getItem(`grocery-category-order-${weekId}`);
      if (stored) setCategoryOrder(JSON.parse(stored));
    } catch {
      setCategoryOrder([]);
    }
  }, [weekId]);

  const list = buildShoppingList({ items, categoryOrder });

  function setChecked({ item, checked, undo = false }: {
    item: ShoppingItem;
    checked: boolean;
    undo?: boolean;
  }) {
    if (!canEdit) return;
    startTransition(async () => {
      updateChecked({ id: item.id, checked });
      const [, error] = await toggleItem({ id: item.id, checked });
      if (error) {
        toast.error(`Couldn't update ${item.name}. Try again.`);
        return;
      }
      if (undo) return;
      toast(checked ? `${item.name} in cart` : `${item.name} back on the list`, {
        id: `grocery-${item.id}`,
        duration: 5000,
        action: {
          label: "Undo",
          onClick: () => setChecked({ item, checked: !checked, undo: true }),
        },
      });
    });
  }

  function handleToggle(item: ShoppingItem) {
    setChecked({ item, checked: !item.checked });
  }

  return (
    <div className="flex flex-col gap-6">
      <ShoppingProgress
        checkedCount={list.checkedCount}
        total={list.total}
        percent={list.percent}
      />

      {!canEdit ? (
        <p className="rounded-lg bg-cream-100 px-3 py-2 text-sm text-mystic-700 dark:bg-mystic-900/60 dark:text-cream-200">
          You can view this list. Ask a team admin for schedule editing access to check items off.
        </p>
      ) : null}

      {list.sections.length === 0 ? (
        <section className="rounded-xl border border-cream-300 bg-cream-50 p-6 text-center dark:border-mystic-700 dark:bg-mystic-900/40">
          <h2 className="text-lg font-semibold text-mystic-900 dark:text-cream-100">
            Everything is in the cart
          </h2>
          <p className="mt-1 text-sm text-mystic-700 dark:text-cream-200">
            {canEdit ? "Open the cart below to put anything back on the list." : "Open the cart below to see all items."}
          </p>
        </section>
      ) : (
        list.sections.map((section) => (
          <section key={section.category} aria-labelledby={sectionId(section.category)}>
            <div className="mb-2 flex items-baseline justify-between">
              <h2
                id={sectionId(section.category)}
                className="text-sm font-semibold uppercase tracking-wide text-mystic-700 dark:text-cream-300"
              >
                {section.category}
              </h2>
              <span className="text-xs text-mystic-600 dark:text-cream-300">
                {section.items.length} left
              </span>
            </div>
            <ul className="divide-y divide-cream-200 overflow-hidden rounded-xl border border-cream-200 bg-background dark:divide-mystic-800 dark:border-mystic-800">
              {section.items.map((item) => (
                <li key={item.id}>
                  <ShoppingRow item={item} disabled={!canEdit} onToggle={handleToggle} />
                </li>
              ))}
            </ul>
          </section>
        ))
      )}

      {list.completed.length > 0 ? (
        <Collapsible open={isCartOpen} onOpenChange={setIsCartOpen}>
          <CollapsibleTrigger className="flex min-h-11 w-full items-center justify-between rounded-lg px-3 text-sm font-semibold text-mystic-700 hover:bg-mystic-50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring dark:text-cream-200 dark:hover:bg-mystic-800">
            <span>In cart · {list.completed.length}</span>
            <ChevronDown
              className={cn("h-4 w-4 transition-transform", isCartOpen && "rotate-180")}
            />
          </CollapsibleTrigger>
          <CollapsibleContent>
            <ul className="mt-2 divide-y divide-cream-200 overflow-hidden rounded-xl border border-cream-200 bg-background dark:divide-mystic-800 dark:border-mystic-800">
              {list.completed.map((item) => (
                <li key={item.id}>
                  <ShoppingRow item={item} disabled={!canEdit} onToggle={handleToggle} />
                </li>
              ))}
            </ul>
          </CollapsibleContent>
        </Collapsible>
      ) : null}
    </div>
  );
}

function ShoppingProgress({
  checkedCount,
  total,
  percent,
}: {
  checkedCount: number;
  total: number;
  percent: number;
}) {
  return (
    <div className="space-y-2">
      <div className="flex items-baseline justify-between text-sm">
        <span className="font-semibold text-mystic-900 dark:text-cream-100">
          {checkedCount} of {total} in cart
        </span>
        <span className="text-mystic-700 dark:text-cream-200">
          {total - checkedCount} left
        </span>
      </div>
      <div
        role="progressbar"
        aria-label="Shopping progress"
        aria-valuemin={0}
        aria-valuemax={total}
        aria-valuenow={checkedCount}
        className="h-2 overflow-hidden rounded-full bg-cream-200 dark:bg-mystic-800"
      >
        <div
          className="h-full rounded-full bg-mystic-600 transition-[width] duration-300 motion-reduce:transition-none dark:bg-cream-300"
          style={{ width: `${percent}%` }}
        />
      </div>
    </div>
  );
}

function ShoppingRow({
  item,
  disabled,
  onToggle,
}: {
  item: ShoppingItem;
  disabled: boolean;
  onToggle: (item: ShoppingItem) => void;
}) {
  return (
    <button
      type="button"
      role="checkbox"
      aria-checked={item.checked}
      disabled={disabled}
      onClick={() => onToggle(item)}
      className="flex min-h-12 w-full items-center gap-3 px-4 py-3 text-left transition-colors hover:bg-mystic-50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring disabled:cursor-default disabled:hover:bg-transparent dark:hover:bg-mystic-800"
    >
      <span
        aria-hidden="true"
        className={cn(
          "flex size-6 shrink-0 items-center justify-center rounded-full border-2 transition-colors",
          item.checked
            ? "border-mystic-600 bg-mystic-600 text-cream-50 dark:border-cream-300 dark:bg-cream-300 dark:text-mystic-900"
            : "border-mystic-400 dark:border-cream-300",
        )}
      >
        {item.checked ? <CheckIcon className="h-4 w-4" /> : null}
      </span>
      <span
        className={cn(
          "min-w-0 flex-1 break-words text-base text-mystic-900 dark:text-cream-100",
          item.checked && "text-muted-foreground line-through",
        )}
      >
        {item.name}
      </span>
    </button>
  );
}

function sectionId(category: string) {
  return `grocery-section-${category.toLowerCase().replace(/[^a-z0-9]+/g, "-")}`;
}
