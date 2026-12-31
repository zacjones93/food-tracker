import { addDays, eachDayOfInterval, format, parseISO } from "date-fns";

// Like Rune, read the calendar part of the stored ISO timestamp. Only the
// viewer's clock (e.g. "today") should change days when changing time zones.
export function scheduleDateKey(value: Date | string) {
  return (value instanceof Date ? value.toISOString() : value).slice(0, 10);
}

export function localScheduleDate(value: Date | string) {
  return parseISO(scheduleDateKey(value));
}

// Match the mobile action's UTC noon convention when saving a chosen day.
export function storedScheduleDate(day: Date | string) {
  const key = typeof day === "string" ? day : format(day, "yyyy-MM-dd");
  return new Date(`${key}T12:00:00Z`);
}

export function defaultScheduleEnd(start: Date) {
  return addDays(start, 6);
}

export function scheduleDaysInRange({
  startDate,
  endDate,
}: {
  startDate?: Date | string | null;
  endDate?: Date | string | null;
}) {
  if (!startDate || !endDate) return [];
  const start = localScheduleDate(startDate);
  const end = localScheduleDate(endDate);
  return start <= end ? eachDayOfInterval({ start, end }) : [];
}
