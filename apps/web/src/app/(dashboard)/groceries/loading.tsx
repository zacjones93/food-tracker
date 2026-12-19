import { ShoppingListSkeleton } from "./_components/shopping-skeleton";

export default function Loading() {
  return (
    <div className="mx-auto flex w-full max-w-2xl flex-col gap-6 p-4 sm:p-6">
      <ShoppingListSkeleton />
    </div>
  );
}
