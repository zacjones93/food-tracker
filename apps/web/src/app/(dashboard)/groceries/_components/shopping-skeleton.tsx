import { Skeleton } from "@/components/ui/skeleton";

export function ShoppingListSkeleton() {
  return (
    <div className="flex flex-col gap-6" role="status" aria-label="Loading groceries">
      <div className="space-y-2">
        <Skeleton className="h-9 w-40" />
        <Skeleton className="h-5 w-56" />
      </div>
      <Skeleton className="h-11 w-full" />
      <Skeleton className="h-3 w-full rounded-full" />
      {Array.from({ length: 2 }, (_, section) => (
        <div key={section} className="space-y-2">
          <Skeleton className="h-5 w-24" />
          {Array.from({ length: 3 }, (_, row) => (
            <Skeleton key={row} className="h-12 w-full" />
          ))}
        </div>
      ))}
    </div>
  );
}
