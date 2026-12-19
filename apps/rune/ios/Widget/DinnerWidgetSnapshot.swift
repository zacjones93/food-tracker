import Foundation

/// The minimal slice of the active workspace that the Home Screen widget may read.
/// Compiled into both the app and the widget extension, so it must not depend on app-only types.
struct DinnerWidgetSnapshot: Codable, Equatable, Sendable {
    static let currentVersion = 1

    struct Dinner: Codable, Equatable, Sendable {
        var name: String
        var emoji: String
        var recipeServerID: String?
        var isMade: Bool
    }

    struct Day: Codable, Equatable, Sendable {
        /// Local calendar day as `yyyy-MM-dd`.
        var dateKey: String
        var dinners: [Dinner]
    }

    var version = Self.currentVersion
    /// Only days that have at least one dinner, sorted ascending.
    var days: [Day]

    func dinners(on date: Date, calendar: Calendar) -> [Dinner] {
        let key = Self.dateKey(for: date, calendar: calendar)
        return days.first { $0.dateKey == key }?.dinners ?? []
    }

    struct Upcoming: Equatable, Sendable {
        var date: Date
        var dinner: Dinner
    }

    /// The first planned day strictly after `date`, if the snapshot still covers one.
    func nextDay(after date: Date, calendar: Calendar) -> Upcoming? {
        let key = Self.dateKey(for: date, calendar: calendar)
        guard let day = days.first(where: { $0.dateKey > key }),
              let dinner = day.dinners.first,
              let dayDate = Self.date(for: day.dateKey, calendar: calendar)
        else { return nil }
        return Upcoming(date: dayDate, dinner: dinner)
    }

    static func dateKey(for date: Date, calendar: Calendar) -> String {
        let parts = calendar.dateComponents([.year, .month, .day], from: date)
        return String(format: "%04d-%02d-%02d", parts.year ?? 0, parts.month ?? 0, parts.day ?? 0)
    }

    static func date(for dateKey: String, calendar: Calendar) -> Date? {
        let parts = dateKey.split(separator: "-").compactMap { Int($0) }
        guard parts.count == 3 else { return nil }
        return calendar.date(from: DateComponents(year: parts[0], month: parts[1], day: parts[2]))
    }
}

/// Where the widget reads the state it shows.
enum DinnerWidgetState: Equatable, Sendable {
    /// No snapshot: signed out, no team workspace loaded yet, or the app group is unavailable.
    case unavailable
    case planned(DinnerWidgetSnapshot)
}

struct DinnerWidgetSnapshotStore: Sendable {
    static let appGroupID = "group.com.wodsmith.listtoladle"
    static let widgetKind = "TonightsDinnerWidget"
    private static let fileName = "dinner-widget-snapshot.json"

    let fileURL: URL?

    static var shared: DinnerWidgetSnapshotStore {
        DinnerWidgetSnapshotStore(
            fileURL: FileManager.default
                .containerURL(forSecurityApplicationGroupIdentifier: appGroupID)?
                .appendingPathComponent(fileName)
        )
    }

    static func inDirectory(_ directory: URL) -> DinnerWidgetSnapshotStore {
        DinnerWidgetSnapshotStore(fileURL: directory.appendingPathComponent(fileName))
    }

    func read() -> DinnerWidgetState {
        guard let fileURL,
              let data = try? Data(contentsOf: fileURL),
              let snapshot = try? JSONDecoder().decode(DinnerWidgetSnapshot.self, from: data),
              snapshot.version == DinnerWidgetSnapshot.currentVersion
        else { return .unavailable }
        return .planned(snapshot)
    }

    func write(_ snapshot: DinnerWidgetSnapshot) throws {
        guard let fileURL else { return }
        try FileManager.default.createDirectory(
            at: fileURL.deletingLastPathComponent(),
            withIntermediateDirectories: true
        )
        // The widget renders while the iPhone is locked, so complete protection would hide it.
        try JSONEncoder().encode(snapshot).write(
            to: fileURL,
            options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication]
        )
    }

    func clear() throws {
        guard let fileURL, FileManager.default.fileExists(atPath: fileURL.path) else { return }
        try FileManager.default.removeItem(at: fileURL)
    }
}

/// What the widget shows for one entry date, derived from the shared snapshot.
struct TonightsDinnerContent: Equatable, Sendable {
    typealias Next = DinnerWidgetSnapshot.Upcoming

    enum Kind: Equatable, Sendable {
        case signedOut
        case planned(DinnerWidgetSnapshot.Dinner, moreCount: Int)
        case nothingPlanned
    }

    var kind: Kind
    var next: Next?
    var url: URL?

    init(state: DinnerWidgetState, date: Date, calendar: Calendar) {
        guard case let .planned(snapshot) = state else {
            kind = .signedOut
            return
        }
        let today = snapshot.dinners(on: date, calendar: calendar)
        // Lead with the first dinner still to cook; once everything is made, keep showing the first.
        if let dinner = today.first(where: { !$0.isMade }) ?? today.first {
            kind = .planned(dinner, moreCount: today.count - 1)
            url = dinner.recipeServerID.flatMap(Self.recipeURL(serverID:))
        } else {
            kind = .nothingPlanned
        }
        next = snapshot.nextDay(after: date, calendar: calendar)
    }

    /// The universal link the app's DeepLinkRouter already opens as a recipe.
    static func recipeURL(serverID: String) -> URL? {
        guard let encoded = serverID.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) else { return nil }
        return URL(string: "https://listtoladle.com/recipes/\(encoded)")
    }
}

/// Timeline dates that keep the widget correct offline: now, then each local midnight the snapshot covers.
enum DinnerWidgetSchedule {
    static func entryDates(for state: DinnerWidgetState, now: Date, calendar: Calendar, maxDays: Int = 8) -> [Date] {
        var dates = [now]
        guard case let .planned(snapshot) = state,
              let lastKey = snapshot.days.last?.dateKey,
              let lastDay = DinnerWidgetSnapshot.date(for: lastKey, calendar: calendar)
        else { return dates }
        var midnight = calendar.startOfDay(for: now)
        for _ in 0..<maxDays {
            guard let next = calendar.date(byAdding: .day, value: 1, to: midnight) else { break }
            midnight = next
            dates.append(midnight)
            // One entry past the last planned day so it rolls over to the empty state.
            if midnight > lastDay { break }
        }
        return dates
    }
}
