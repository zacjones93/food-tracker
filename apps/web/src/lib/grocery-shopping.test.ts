import assert from "node:assert/strict";
import test from "node:test";
import { buildShoppingList, pickShoppingWeek, UNCATEGORIZED } from "./grocery-shopping";

const item = (id: string, overrides: Partial<{ checked: boolean; order: number; category: string | null }> = {}) => ({
  id,
  name: id,
  checked: false,
  order: 0,
  category: null as string | null,
  ...overrides,
});

test("opens the requested week when it is available", () => {
  const weeks = [
    { id: "a", status: "current", startDate: new Date(2026, 11, 13) },
    { id: "b", status: "upcoming", startDate: new Date(2026, 11, 20) },
  ];
  assert.equal(pickShoppingWeek({ weeks, requestedWeekId: "b" })?.id, "b");
  assert.equal(pickShoppingWeek({ weeks, requestedWeekId: "missing" })?.id, "a");
});

test("falls back to the latest current week, then the soonest upcoming week", () => {
  assert.equal(
    pickShoppingWeek({
      weeks: [
        { id: "old", status: "current", startDate: new Date(2026, 11, 6) },
        { id: "new", status: "current", startDate: new Date(2026, 11, 13) },
      ],
    })?.id,
    "new",
  );
  assert.equal(
    pickShoppingWeek({
      weeks: [
        { id: "later", status: "upcoming", startDate: new Date(2026, 11, 27) },
        { id: "sooner", status: "upcoming", startDate: new Date(2026, 11, 20) },
        { id: "gone", status: "archived", startDate: new Date(2026, 11, 1) },
      ],
    })?.id,
    "sooner",
  );
  assert.equal(pickShoppingWeek({ weeks: [{ id: "gone", status: "archived", startDate: null }] }), null);
});

test("groups remaining items by saved category order and collects checked items", () => {
  const list = buildShoppingList({
    items: [
      item("milk", { category: "Dairy", order: 2 }),
      item("apples", { category: "Produce", order: 1 }),
      item("foil", { order: 0 }),
      item("cheese", { category: "Dairy", order: 3, checked: true }),
      item("steak", { category: "Meat", order: 4 }),
    ],
    categoryOrder: ["Dairy", "Produce"],
  });

  assert.deepEqual(
    list.sections.map((section) => [section.category, section.items.map((entry) => entry.id)]),
    [
      ["Dairy", ["milk"]],
      ["Produce", ["apples"]],
      ["Meat", ["steak"]],
      [UNCATEGORIZED, ["foil"]],
    ],
  );
  assert.deepEqual(list.completed.map((entry) => entry.id), ["cheese"]);
  assert.equal(list.total, 5);
  assert.equal(list.checkedCount, 1);
  assert.equal(list.remainingCount, 4);
  assert.equal(list.percent, 20);
});

test("reports an empty list without dividing by zero", () => {
  const list = buildShoppingList({ items: [] });
  assert.deepEqual(list.sections, []);
  assert.equal(list.percent, 0);
});

test("a fully checked list has no remaining sections", () => {
  const list = buildShoppingList({ items: [item("a", { checked: true }), item("b", { checked: true })] });
  assert.equal(list.sections.length, 0);
  assert.equal(list.percent, 100);
});
