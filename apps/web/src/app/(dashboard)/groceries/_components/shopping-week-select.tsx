"use client";

import { useTransition } from "react";
import { parseAsString, useQueryState } from "nuqs";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";

interface ShoppingWeekSelectProps {
  weeks: Array<{ id: string; name: string; emoji: string | null; status: string }>;
  selectedWeekId: string;
}

const STATUS_LABELS: Record<string, string> = {
  current: "Current",
  upcoming: "Upcoming",
  archived: "Archived",
};

export function ShoppingWeekSelect({ weeks, selectedWeekId }: ShoppingWeekSelectProps) {
  const [isPending, startTransition] = useTransition();
  const [, setWeek] = useQueryState(
    "week",
    parseAsString.withOptions({ shallow: false, history: "push", startTransition }),
  );

  return (
    <Select
      value={selectedWeekId}
      onValueChange={(weekId) => void setWeek(weekId)}
      disabled={isPending}
    >
      <SelectTrigger className="min-h-11" aria-label="Week to shop for">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {weeks.map((week) => (
          <SelectItem key={week.id} value={week.id}>
            {week.emoji ? `${week.emoji} ` : ""}
            {week.name}
            <span className="ml-2 text-xs text-muted-foreground">
              {STATUS_LABELS[week.status] ?? week.status}
            </span>
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}
