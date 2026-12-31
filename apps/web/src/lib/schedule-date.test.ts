import assert from "node:assert/strict";
import test from "node:test";
import { toLocalDateKey } from "./meal-plan-today";
import {
  defaultScheduleEnd,
  localScheduleDate,
  scheduleDaysInRange,
  storedScheduleDate,
} from "./schedule-date";

test("stored days round-trip through the local picker and mobile UTC noon", () => {
  for (const value of [
    "2026-12-31",
    new Date("2026-12-31T00:00:00Z"),
    new Date("2026-12-31T07:00:00Z"),
    "2026-12-31T12:00:00.000Z",
  ]) {
    const day = localScheduleDate(value);
    assert.equal(toLocalDateKey(day), "2026-12-31");
    assert.equal(storedScheduleDate(day).toISOString(), "2026-12-31T12:00:00.000Z");
  }
});

test("the default week includes seven days across both DST transitions", () => {
  for (const start of ["2026-03-08", "2026-11-01"]) {
    const end = defaultScheduleEnd(localScheduleDate(start));
    const days = scheduleDaysInRange({
      startDate: new Date(start),
      endDate: storedScheduleDate(end),
    });
    assert.equal(days.length, 7);
    assert.equal(toLocalDateKey(days[0]), start);
    assert.equal(days[6].getDay(), 6);
  }
});

test("custom ranges include both endpoints across New Year", () => {
  const days = scheduleDaysInRange({
    startDate: "2026-12-31T00:00:00Z",
    endDate: storedScheduleDate("2027-01-01"),
  });
  assert.deepEqual(days.map(toLocalDateKey), ["2026-12-31", "2027-01-01"]);
});
