import Foundation
import WidgetKit

@MainActor
protocol DinnerWidgetPublishing: AnyObject {
    /// `nil` removes the shared snapshot so the widget shows its signed-out state.
    func publish(_ snapshot: DinnerWidgetSnapshot?)
}

@MainActor
final class DinnerWidgetPublisher: DinnerWidgetPublishing {
    private let store: DinnerWidgetSnapshotStore
    private let reloadTimelines: @MainActor () -> Void
    private var lastPublished: DinnerWidgetState?

    init(
        store: DinnerWidgetSnapshotStore = .shared,
        reloadTimelines: @escaping @MainActor () -> Void = {
            WidgetCenter.shared.reloadTimelines(ofKind: DinnerWidgetSnapshotStore.widgetKind)
        }
    ) {
        self.store = store
        self.reloadTimelines = reloadTimelines
    }

    func publish(_ snapshot: DinnerWidgetSnapshot?) {
        let state: DinnerWidgetState = snapshot.map(DinnerWidgetState.planned) ?? .unavailable
        if lastPublished == nil { lastPublished = store.read() }
        guard state != lastPublished else { return }
        do {
            if let snapshot { try store.write(snapshot) } else { try store.clear() }
            lastPublished = state
            reloadTimelines()
        } catch {
            // Leave the cache unset so the next publish retries the write.
            lastPublished = nil
        }
    }
}

extension DinnerWidgetSnapshot {
    static let horizonDays = 8

    /// Dinners from today through the horizon. Prep steps and non-dinner recipes stay out of the widget.
    static func make(from workspace: FoodWorkspace, now: Date, calendar: Calendar) -> DinnerWidgetSnapshot {
        let today = calendar.startOfDay(for: now)
        let end = calendar.date(byAdding: .day, value: horizonDays, to: today) ?? today
        let recipesByID = Dictionary(workspace.recipes.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })

        let activeWeeks = Set(workspace.weeks.filter { $0.status != .archived }.map(\.id))
        var byDay: [String: [(order: Int, dinner: Dinner)]] = [:]
        for scheduled in workspace.scheduledRecipes {
            guard activeWeeks.contains(scheduled.weekID),
                  scheduled.scheduledForWeekRecipeID == nil,
                  scheduled.sourceRecipeRelationID == nil,
                  let date = scheduled.scheduledDate,
                  date >= today, date < end,
                  let recipe = recipesByID[scheduled.recipeID],
                  isDinner(recipe)
            else { continue }
            byDay[dateKey(for: date, calendar: calendar), default: []].append((
                scheduled.order,
                Dinner(
                    name: recipe.name,
                    emoji: recipe.emoji,
                    recipeServerID: recipe.serverID,
                    isMade: scheduled.made
                )
            ))
        }

        let days = byDay.keys.sorted().map { key in
            Day(dateKey: key, dinners: byDay[key, default: []].sorted { $0.order < $1.order }.map(\.dinner))
        }
        return DinnerWidgetSnapshot(days: days)
    }

    private static func isDinner(_ recipe: Recipe) -> Bool {
        guard recipe.recipeType != .coffeeDrink else { return false }
        let mealType = recipe.mealType.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        return mealType.isEmpty || mealType == "dinner"
    }
}
