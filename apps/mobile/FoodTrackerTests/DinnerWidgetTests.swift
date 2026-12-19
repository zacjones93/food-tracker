import Foundation
import XCTest
@testable import FoodTracker

@MainActor
final class DinnerWidgetTests: XCTestCase {
    private var calendar: Calendar = {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "America/Denver")!
        return calendar
    }()

    private func day(_ offset: Int, hour: Int = 0, from base: Date) -> Date {
        let start = calendar.startOfDay(for: base)
        let date = calendar.date(byAdding: .day, value: offset, to: start)!
        return calendar.date(byAdding: .hour, value: hour, to: date)!
    }

    private var now: Date {
        calendar.date(from: DateComponents(year: 2026, month: 12, day: 18, hour: 17))!
    }

    private func workspace(
        recipes: [Recipe],
        scheduled: [ScheduledRecipe]
    ) -> FoodWorkspace {
        FoodWorkspace(
            recipes: recipes,
            weeks: [WeekPlan(id: "week", name: "This week")],
            scheduledRecipes: scheduled,
            groceryItems: [],
            recipeBooks: [],
            groceryTemplates: [],
            outbox: []
        )
    }

    func testArchivedDinnerIsAbsentFromWidget() {
        var plan = workspace(
            recipes: [Recipe(id: "pasta", name: "Pasta")],
            scheduled: [ScheduledRecipe(id: "meal", weekID: "week", recipeID: "pasta", scheduledDate: now)]
        )
        plan.weeks[0].status = .archived
        XCTAssertTrue(DinnerWidgetSnapshot.make(from: plan, now: now, calendar: calendar).days.isEmpty)
    }

    func testSnapshotKeepsDinnersAndExcludesPrepAndOtherMeals() {
        let pasta = Recipe(id: "pasta", serverID: "rcp_pasta", name: "Pasta", emoji: "🍝")
        let dough = Recipe(id: "dough", name: "Pizza dough")
        let oats = Recipe(id: "oats", name: "Overnight oats", mealType: "Breakfast")
        let latte = Recipe(id: "latte", name: "Latte", recipeType: .coffeeDrink)
        let snapshot = DinnerWidgetSnapshot.make(
            from: workspace(
                recipes: [pasta, dough, oats, latte],
                scheduled: [
                    ScheduledRecipe(id: "main", weekID: "week", recipeID: "pasta", scheduledDate: day(0, from: now), order: 1, made: true),
                    ScheduledRecipe(
                        id: "prep",
                        weekID: "week",
                        recipeID: "dough",
                        scheduledForWeekRecipeID: "main",
                        sourceRecipeRelationID: "relation",
                        scheduledDate: day(0, from: now),
                        order: 0
                    ),
                    ScheduledRecipe(id: "breakfast", weekID: "week", recipeID: "oats", scheduledDate: day(0, from: now)),
                    ScheduledRecipe(id: "coffee", weekID: "week", recipeID: "latte", scheduledDate: day(0, from: now)),
                    ScheduledRecipe(id: "unscheduled", weekID: "week", recipeID: "pasta")
                ]
            ),
            now: now,
            calendar: calendar
        )

        XCTAssertEqual(snapshot.days, [
            DinnerWidgetSnapshot.Day(dateKey: "2026-12-18", dinners: [
                DinnerWidgetSnapshot.Dinner(name: "Pasta", emoji: "🍝", recipeServerID: "rcp_pasta", isMade: true)
            ])
        ])
    }

    func testSnapshotCoversOnlyTodayThroughHorizonInDayOrder() {
        let recipes = (0..<4).map { Recipe(id: "r\($0)", name: "Dinner \($0)") }
        let snapshot = DinnerWidgetSnapshot.make(
            from: workspace(
                recipes: recipes,
                scheduled: [
                    ScheduledRecipe(weekID: "week", recipeID: "r0", scheduledDate: day(-1, from: now)),
                    ScheduledRecipe(weekID: "week", recipeID: "r1", scheduledDate: day(DinnerWidgetSnapshot.horizonDays, from: now)),
                    ScheduledRecipe(weekID: "week", recipeID: "r2", scheduledDate: day(2, from: now), order: 1),
                    ScheduledRecipe(weekID: "week", recipeID: "r3", scheduledDate: day(2, hour: 3, from: now), order: 0)
                ]
            ),
            now: now,
            calendar: calendar
        )

        XCTAssertEqual(snapshot.days.map(\.dateKey), ["2026-12-20"])
        XCTAssertEqual(snapshot.days.first?.dinners.map(\.name), ["Dinner 3", "Dinner 2"])
    }

    func testContentRollsOverToTheNextLocalDay() {
        let snapshot = DinnerWidgetSnapshot(days: [
            .init(dateKey: "2026-12-18", dinners: [.init(name: "Pasta", emoji: "🍝", recipeServerID: "rcp_pasta", isMade: false)]),
            .init(dateKey: "2026-12-20", dinners: [.init(name: "Bowls", emoji: "🥢", recipeServerID: nil, isMade: false)])
        ])

        let tonight = TonightsDinnerContent(state: .planned(snapshot), date: now, calendar: calendar)
        XCTAssertEqual(tonight.kind, .planned(snapshot.days[0].dinners[0], moreCount: 0))
        XCTAssertEqual(tonight.url, URL(string: "https://listtoladle.com/recipes/rcp_pasta"))
        XCTAssertEqual(tonight.next?.dinner.name, "Bowls")

        let tomorrow = TonightsDinnerContent(state: .planned(snapshot), date: day(1, hour: 0, from: now), calendar: calendar)
        XCTAssertEqual(tomorrow.kind, .nothingPlanned)
        XCTAssertNil(tomorrow.url)
        XCTAssertEqual(tomorrow.next?.date, day(2, from: now))

        let localOnly = TonightsDinnerContent(state: .planned(snapshot), date: day(2, hour: 9, from: now), calendar: calendar)
        XCTAssertEqual(localOnly.kind, .planned(snapshot.days[1].dinners[0], moreCount: 0))
        XCTAssertNil(localOnly.url, "A recipe that has not synced has no server link yet")
        XCTAssertNil(localOnly.next)

        XCTAssertEqual(TonightsDinnerContent(state: .unavailable, date: now, calendar: calendar).kind, .signedOut)
    }

    func testContentLeadsWithTheDinnerStillToMake() {
        let made = DinnerWidgetSnapshot.Dinner(name: "Soup", emoji: "🍲", recipeServerID: "a", isMade: true)
        let open = DinnerWidgetSnapshot.Dinner(name: "Salad", emoji: "🥗", recipeServerID: "b", isMade: false)
        let snapshot = DinnerWidgetSnapshot(days: [.init(dateKey: "2026-12-18", dinners: [made, open])])

        let content = TonightsDinnerContent(state: .planned(snapshot), date: now, calendar: calendar)

        XCTAssertEqual(content.kind, .planned(open, moreCount: 1))
    }

    func testTimelineAddsMidnightsThroughTheDayAfterTheLastDinner() {
        let snapshot = DinnerWidgetSnapshot(days: [.init(dateKey: "2026-12-20", dinners: [])])

        let dates = DinnerWidgetSchedule.entryDates(for: .planned(snapshot), now: now, calendar: calendar)

        XCTAssertEqual(dates, [now, day(1, from: now), day(2, from: now), day(3, from: now)])
        XCTAssertEqual(DinnerWidgetSchedule.entryDates(for: .unavailable, now: now, calendar: calendar), [now])
    }

    func testStorePublishesOnlyLoadedTeamWorkspaceAndClearsOnSignOutAndTeamChange() throws {
        let directory = FileManager.default.temporaryDirectory
            .appending(path: "DinnerWidgetTests-\(UUID().uuidString)", directoryHint: .isDirectory)
        defer { try? FileManager.default.removeItem(at: directory) }
        let snapshotStore = DinnerWidgetSnapshotStore.inDirectory(directory)
        var reloads = 0
        let publisher = DinnerWidgetPublisher(store: snapshotStore) { reloads += 1 }

        let userID = "widget_user_\(UUID().uuidString)"
        let teamA = "team_a"
        let storage = JSONWorkspaceStorage.principal(userID: userID, teamID: teamA)
        defer { try? JSONWorkspaceStorage.removeAll(userID: userID) }
        let today = Calendar.autoupdatingCurrent.startOfDay(for: .now)
        try storage.save(workspace(
            recipes: [Recipe(id: "pasta", serverID: "rcp_pasta", name: "Pasta")],
            scheduled: [ScheduledRecipe(weekID: "week", recipeID: "pasta", scheduledDate: today)]
        ))

        let store = FoodTrackerStore(dinnerWidget: publisher)
        store.activateWorkspace(userID: userID, teamID: teamA)
        guard case let .planned(snapshot) = snapshotStore.read() else { return XCTFail("Expected a snapshot") }
        XCTAssertEqual(snapshot.days.first?.dinners.first?.name, "Pasta")
        XCTAssertEqual(reloads, 1)

        store.refreshDinnerWidget()
        XCTAssertEqual(reloads, 1, "An unchanged snapshot should not reload widget timelines")

        store.activateWorkspace(userID: userID, teamID: "team_b")
        XCTAssertEqual(snapshotStore.read(), .unavailable, "A team that has not loaded must not show the previous team's dinner")

        store.activateWorkspace(userID: userID, teamID: teamA)
        XCTAssertNotEqual(snapshotStore.read(), .unavailable)

        store.deactivateWorkspace()
        XCTAssertEqual(snapshotStore.read(), .unavailable)
        XCTAssertFalse(FileManager.default.fileExists(atPath: directory.appending(path: "dinner-widget-snapshot.json").path))
    }
}
