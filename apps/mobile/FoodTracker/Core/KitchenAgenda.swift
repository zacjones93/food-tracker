import Foundation

/// What the Plan tab leads with: meals named for today and the prep work coming up.
struct PlanAgenda: Hashable {
    struct Entry: Identifiable, Hashable {
        var scheduled: ScheduledRecipe
        var recipe: Recipe
        var week: WeekPlan
        var parentRecipe: Recipe?

        var id: String { scheduled.id }
        var isPreparation: Bool { scheduled.scheduledForWeekRecipeID != nil }
    }

    var todayMeals: [Entry]
    var upcomingPreparations: [Entry]

    static func make(
        workspace: FoodWorkspace,
        now: Date = .now,
        calendar: Calendar = .autoupdatingCurrent,
        preparationHorizonDays: Int = 7
    ) -> PlanAgenda {
        let today = calendar.startOfDay(for: now)
        let horizon = calendar.date(byAdding: .day, value: preparationHorizonDays, to: today) ?? today
        let weeksByID = Dictionary(
            workspace.weeks.filter { $0.status != .archived }.map { ($0.id, $0) },
            uniquingKeysWith: { first, _ in first }
        )
        let recipesByID = Dictionary(workspace.recipes.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        let scheduledByID = Dictionary(
            workspace.scheduledRecipes.map { ($0.id, $0) },
            uniquingKeysWith: { first, _ in first }
        )

        var todayMeals: [Entry] = []
        var preparations: [Entry] = []
        for scheduled in workspace.scheduledRecipes {
            guard let date = scheduled.scheduledDate,
                  let week = weeksByID[scheduled.weekID],
                  let recipe = recipesByID[scheduled.recipeID]
            else { continue }
            let day = calendar.startOfDay(for: date)
            let parentRecipe = scheduled.scheduledForWeekRecipeID
                .flatMap { scheduledByID[$0] }
                .flatMap { recipesByID[$0.recipeID] }
            let entry = Entry(scheduled: scheduled, recipe: recipe, week: week, parentRecipe: parentRecipe)

            if entry.isPreparation {
                if !scheduled.made, day >= today, day < horizon { preparations.append(entry) }
            } else if day == today {
                todayMeals.append(entry)
            }
        }

        return PlanAgenda(
            todayMeals: todayMeals.sorted(by: { $0.scheduled.order < $1.scheduled.order }),
            upcomingPreparations: preparations.sorted { lhs, rhs in
                let lhsDay = calendar.startOfDay(for: lhs.scheduled.scheduledDate ?? .distantFuture)
                let rhsDay = calendar.startOfDay(for: rhs.scheduled.scheduledDate ?? .distantFuture)
                if lhsDay != rhsDay { return lhsDay < rhsDay }
                return lhs.scheduled.order < rhs.scheduled.order
            }
        )
    }
}

/// Pure shopping-mode rules for the Groceries tab.
enum GroceryShopping {
    struct CategoryGroup: Identifiable, Hashable {
        var category: String
        var items: [GroceryItem]
        var id: String { category }
    }

    struct Progress: Hashable {
        var checked: Int
        var total: Int

        var remaining: Int { total - checked }
        var fraction: Double { total == 0 ? 0 : Double(checked) / Double(total) }
        var isComplete: Bool { total > 0 && checked == total }
    }

    static let uncategorized = "Other"

    /// Unchecked items grouped by category, ordered the same way as the week's list editor.
    static func remainingGroups(_ items: [GroceryItem]) -> [CategoryGroup] {
        let grouped = Dictionary(grouping: items.filter { !$0.isChecked }) { categoryName(for: $0) }
        return grouped.keys
            .sorted { $0.localizedCaseInsensitiveCompare($1) == .orderedAscending }
            .map { CategoryGroup(category: $0, items: grouped[$0, default: []].sorted { $0.order < $1.order }) }
    }

    static func completed(_ items: [GroceryItem]) -> [GroceryItem] {
        items.filter(\.isChecked).sorted { lhs, rhs in
            let lhsCategory = categoryName(for: lhs)
            let rhsCategory = categoryName(for: rhs)
            if lhsCategory != rhsCategory {
                return lhsCategory.localizedCaseInsensitiveCompare(rhsCategory) == .orderedAscending
            }
            return lhs.order < rhs.order
        }
    }

    static func progress(_ items: [GroceryItem]) -> Progress {
        Progress(checked: items.filter(\.isChecked).count, total: items.count)
    }

    /// Weeks worth shopping for: current first, then upcoming, each by start date.
    static func shoppableWeeks(_ weeks: [WeekPlan]) -> [WeekPlan] {
        weeks.filter { $0.status != .archived }.sorted { lhs, rhs in
            if lhs.status != rhs.status { return lhs.status == .current }
            return (lhs.startDate ?? .distantFuture) < (rhs.startDate ?? .distantFuture)
        }
    }

    /// The week shopping mode opens on: the one covering today, else the current week, else the next upcoming week.
    static func defaultWeek(
        _ weeks: [WeekPlan],
        now: Date = .now,
        calendar: Calendar = .autoupdatingCurrent
    ) -> WeekPlan? {
        let candidates = shoppableWeeks(weeks)
        let today = calendar.startOfDay(for: now)
        let covering = candidates.filter { week in
            guard let start = week.startDate ?? week.endDate, let end = week.endDate ?? week.startDate else { return false }
            return calendar.startOfDay(for: min(start, end)) <= today && today <= calendar.startOfDay(for: max(start, end))
        }
        return covering.first { $0.status == .current }
            ?? covering.first
            ?? candidates.first { $0.status == .current }
            ?? candidates.first
    }

    /// Keep a remembered week only while it is still active.
    static func resolveWeek(
        selectedID: String?,
        in weeks: [WeekPlan],
        now: Date = .now,
        calendar: Calendar = .autoupdatingCurrent
    ) -> WeekPlan? {
        if let selectedID, let week = weeks.first(where: { $0.id == selectedID && $0.status != .archived }) { return week }
        return defaultWeek(weeks, now: now, calendar: calendar)
    }

    private static func categoryName(for item: GroceryItem) -> String {
        let category = item.category.trimmingCharacters(in: .whitespacesAndNewlines)
        return category.isEmpty ? uncategorized : category
    }
}
