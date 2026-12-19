import { Suspense } from "react";
import { getWeeksAction } from "./weeks.actions";
import { WeeksBoard } from "./_components/weeks-board";
import { TodayPlan } from "./_components/today-plan";
import { Button } from "@/components/ui/button";
import { Plus } from "@/components/ui/themed-icons";
import Link from "next/link";
import { WeeksBoardSkeleton } from "./_components/schedule-skeletons";

async function SchedulePlanContent() {
  const [data] = await getWeeksAction();
  const weeks = data?.weeks || [];
  const activeWeeks = weeks.filter((week) => week.status !== "archived");

  return (
    <>
      <TodayPlan weeks={activeWeeks} />
      {weeks.length > 0 ? (
        <section aria-labelledby="all-weeks-heading" className="space-y-4">
          <h2
            id="all-weeks-heading"
            className="font-heading text-2xl text-mystic-900 dark:text-cream-100"
          >
            All weeks
          </h2>
          <WeeksBoard weeks={weeks} />
        </section>
      ) : null}
    </>
  );
}

export default function SchedulePage() {
  return (
    <div className="flex flex-col gap-8 p-6">
        <div className="flex flex-col sm:flex-row gap-4 items-center sm:justify-between justify-center">
          <div>
            <h1 className="text-3xl font-bold tracking-tight text-center sm:text-left text-mystic-900 dark:text-cream-100">Food Schedule</h1>
            <p className="text-mystic-700 dark:text-cream-200">What&apos;s cooking today, and the weeks ahead</p>
          </div>
          <Button asChild>
            <Link href="/schedule/create">
              <Plus className="h-4 w-4 mr-2 dark:text-cream-100" />
              New Week
            </Link>
          </Button>
        </div>

      <Suspense fallback={<WeeksBoardSkeleton />}>
        <SchedulePlanContent />
      </Suspense>
    </div>
  );
}
