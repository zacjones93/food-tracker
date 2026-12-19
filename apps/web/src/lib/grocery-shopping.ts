export const UNCATEGORIZED = "Uncategorized";

export interface ShoppingItem {
  id: string;
  name: string;
  checked: boolean;
  order: number | null;
  category: string | null;
}

export interface ShoppingWeekOption {
  id: string;
  status: string;
  startDate: Date | string | null;
}

export interface ShoppingSection<T extends ShoppingItem> {
  category: string;
  items: T[];
}

export interface ShoppingList<T extends ShoppingItem> {
  sections: ShoppingSection<T>[];
  completed: T[];
  total: number;
  checkedCount: number;
  remainingCount: number;
  percent: number;
}

/**
 * The week a shopping trip opens on: the requested one when it is still
 * available, else the current week, else the soonest upcoming week.
 */
export function pickShoppingWeek<T extends ShoppingWeekOption>({
  weeks,
  requestedWeekId,
}: {
  weeks: T[];
  requestedWeekId?: string | null;
}): T | null {
  if (requestedWeekId) {
    const requested = weeks.find((week) => week.id === requestedWeekId);
    if (requested) return requested;
  }

  const current = weeks
    .filter((week) => week.status === "current")
    .sort((left, right) => timeOf(right.startDate) - timeOf(left.startDate))[0];
  if (current) return current;

  const upcoming = weeks
    .filter((week) => week.status === "upcoming")
    .sort((left, right) => timeOf(left.startDate) - timeOf(right.startDate))[0];
  return upcoming ?? null;
}

/**
 * Splits a grocery list into what is still to get, grouped by category in
 * the household's saved order, and what is already in the cart.
 */
export function buildShoppingList<T extends ShoppingItem>({
  items,
  categoryOrder = [],
}: {
  items: T[];
  categoryOrder?: string[];
}): ShoppingList<T> {
  const byOrder = [...items].sort(
    (left, right) => (left.order ?? 0) - (right.order ?? 0),
  );
  const grouped = new Map<string, T[]>();
  const completed: T[] = [];

  for (const item of byOrder) {
    if (item.checked) {
      completed.push(item);
      continue;
    }
    const category = item.category?.trim() || UNCATEGORIZED;
    grouped.set(category, [...(grouped.get(category) ?? []), item]);
  }

  const firstSeen = [...grouped.keys()];
  const rank = (category: string) => {
    const saved = categoryOrder.indexOf(category);
    if (saved !== -1) return saved;
    if (category === UNCATEGORIZED) return Number.MAX_SAFE_INTEGER;
    return categoryOrder.length + firstSeen.indexOf(category);
  };

  const sections = firstSeen
    .sort((left, right) => rank(left) - rank(right))
    .map((category) => ({ category, items: grouped.get(category) ?? [] }));

  const total = items.length;
  const checkedCount = completed.length;

  return {
    sections,
    completed,
    total,
    checkedCount,
    remainingCount: total - checkedCount,
    percent: total === 0 ? 0 : Math.round((checkedCount / total) * 100),
  };
}

function timeOf(date: Date | string | null): number {
  if (!date) return 0;
  return (date instanceof Date ? date : new Date(date)).getTime();
}
