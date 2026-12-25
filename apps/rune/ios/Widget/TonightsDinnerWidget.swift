import SwiftUI
import WidgetKit

@main
struct FoodTrackerWidgetBundle: WidgetBundle {
    var body: some Widget {
        TonightsDinnerWidget()
        if #available(iOS 26.0, *) {
            RecipeTimerActivity()
        }
    }
}

struct TonightsDinnerWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: DinnerWidgetSnapshotStore.widgetKind, provider: TonightsDinnerProvider()) { entry in
            TonightsDinnerView(entry: entry)
                .containerBackground(Color.widgetPaper, for: .widget)
        }
        .configurationDisplayName("Tonight's Dinner")
        .description("See what's for dinner today and open the recipe.")
        .supportedFamilies([.systemSmall, .systemMedium])
    }
}

struct TonightsDinnerEntry: TimelineEntry {
    let date: Date
    let state: DinnerWidgetState
}

struct TonightsDinnerProvider: TimelineProvider {
    func placeholder(in context: Context) -> TonightsDinnerEntry {
        TonightsDinnerEntry(date: .now, state: .planned(.sample(today: .now)))
    }

    func getSnapshot(in context: Context, completion: @escaping (TonightsDinnerEntry) -> Void) {
        let state = DinnerWidgetSnapshotStore.shared.read()
        if context.isPreview, case .unavailable = state {
            completion(placeholder(in: context))
        } else {
            completion(TonightsDinnerEntry(date: .now, state: state))
        }
    }

    func getTimeline(in context: Context, completion: @escaping (Timeline<TonightsDinnerEntry>) -> Void) {
        let state = DinnerWidgetSnapshotStore.shared.read()
        let entries = DinnerWidgetSchedule
            .entryDates(for: state, now: .now, calendar: .autoupdatingCurrent)
            .map { TonightsDinnerEntry(date: $0, state: state) }
        completion(Timeline(entries: entries, policy: .atEnd))
    }
}

struct TonightsDinnerView: View {
    @Environment(\.widgetFamily) private var family
    let entry: TonightsDinnerEntry

    private var content: TonightsDinnerContent {
        TonightsDinnerContent(state: entry.state, date: entry.date, calendar: .autoupdatingCurrent)
    }

    var body: some View {
        let content = content
        Group {
            switch family {
            case .systemMedium: medium(content)
            default: small(content)
            }
        }
        .widgetURL(content.url)
    }

    private func small(_ content: TonightsDinnerContent) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Eyebrow(text: "Tonight")
            switch content.kind {
            case .signedOut:
                Spacer(minLength: 0)
                MessageText(title: "Open List To Ladle", detail: "to see tonight's dinner")
            case let .planned(dinner, moreCount):
                EmojiTile(emoji: dinner.emoji, size: 40)
                Spacer(minLength: 0)
                DinnerName(name: dinner.name, lineLimit: 3)
                StatusLine(isMade: dinner.isMade, moreCount: moreCount)
            case .nothingPlanned:
                Spacer(minLength: 0)
                MessageText(
                    title: "No dinner planned",
                    detail: content.next.map(nextDescription) ?? "Plan one in List To Ladle"
                )
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    private func medium(_ content: TonightsDinnerContent) -> some View {
        HStack(alignment: .top, spacing: 14) {
            VStack(alignment: .leading, spacing: 6) {
                Eyebrow(text: "Tonight")
                switch content.kind {
                case .signedOut:
                    Spacer(minLength: 0)
                    MessageText(title: "Open List To Ladle", detail: "Sign in to see tonight's dinner")
                case let .planned(dinner, moreCount):
                    Spacer(minLength: 0)
                    DinnerName(name: dinner.name, lineLimit: 2)
                    StatusLine(isMade: dinner.isMade, moreCount: moreCount)
                    if let next = content.next {
                        Divider().overlay(Color.widgetBorder)
                        Text(nextDescription(next))
                            .font(.caption)
                            .foregroundStyle(Color.widgetSecondaryInk)
                            .lineLimit(1)
                    }
                case .nothingPlanned:
                    Spacer(minLength: 0)
                    MessageText(
                        title: "No dinner planned",
                        detail: content.next.map(nextDescription) ?? "Plan this week in List To Ladle"
                    )
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)

            if case let .planned(dinner, _) = content.kind {
                EmojiTile(emoji: dinner.emoji, size: 64)
            }
        }
    }

    private func nextDescription(_ next: TonightsDinnerContent.Next) -> String {
        let weekday = next.date.formatted(.dateTime.weekday(.abbreviated))
        return "Next: \(weekday) · \(next.dinner.name)"
    }
}

private struct Eyebrow: View {
    let text: String

    var body: some View {
        Text(text.uppercased())
            .font(.caption2.weight(.semibold))
            .tracking(0.8)
            .foregroundStyle(Color.widgetAccent)
            .widgetAccentable()
    }
}

private struct EmojiTile: View {
    let emoji: String
    let size: CGFloat

    var body: some View {
        Text(emoji.isEmpty ? "🍽️" : emoji)
            .font(.system(size: size * 0.55))
            .frame(width: size, height: size)
            .background(Color.widgetAccent.opacity(0.1), in: RoundedRectangle(cornerRadius: 12))
            .accessibilityHidden(true)
    }
}

private struct DinnerName: View {
    let name: String
    let lineLimit: Int

    var body: some View {
        Text(name)
            .font(.system(.headline, design: .serif, weight: .semibold))
            .foregroundStyle(Color.widgetDeep)
            .lineLimit(lineLimit)
            .minimumScaleFactor(0.85)
            .fixedSize(horizontal: false, vertical: true)
    }
}

private struct StatusLine: View {
    let isMade: Bool
    let moreCount: Int

    var body: some View {
        HStack(spacing: 4) {
            if isMade {
                Image(systemName: "checkmark.circle.fill")
                    .foregroundStyle(Color.widgetSuccess)
                Text("Made")
            }
            if isMade, moreCount > 0 { Text("·") }
            if moreCount > 0 { Text("+\(moreCount) more") }
        }
        .font(.caption)
        .foregroundStyle(Color.widgetSecondaryInk)
        .lineLimit(1)
    }
}

private struct MessageText: View {
    let title: String
    let detail: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(title)
                .font(.system(.subheadline, design: .serif, weight: .semibold))
                .foregroundStyle(Color.widgetDeep)
            if let detail {
                Text(detail)
                    .font(.caption)
                    .foregroundStyle(Color.widgetSecondaryInk)
                    .lineLimit(2)
            }
        }
        .accessibilityElement(children: .combine)
    }
}

/// Mirrors the app's DesignSystem palette; that file depends on UIApplication, which extensions cannot use.
private extension Color {
    static let widgetAccent = adaptive(light: 0x6B4E71, dark: 0xB8A9C9)
    static let widgetDeep = adaptive(light: 0x2D1F3D, dark: 0xFEFBF6)
    static let widgetPaper = adaptive(light: 0xFEFBF6, dark: 0x201928)
    static let widgetBorder = adaptive(light: 0xE4D9C0, dark: 0x4C3E57)
    static let widgetSecondaryInk = adaptive(light: 0x504435, dark: 0xC9BEB0)
    static let widgetSuccess = adaptive(light: 0x3F6945, dark: 0x8DBD91)

    static func adaptive(light: UInt, dark: UInt) -> Color {
        Color(UIColor { traits in
            let rgb = traits.userInterfaceStyle == .dark ? dark : light
            return UIColor(
                red: CGFloat((rgb >> 16) & 0xFF) / 255,
                green: CGFloat((rgb >> 8) & 0xFF) / 255,
                blue: CGFloat(rgb & 0xFF) / 255,
                alpha: 1
            )
        })
    }
}

extension DinnerWidgetSnapshot {
    static func sample(today: Date, calendar: Calendar = .autoupdatingCurrent) -> DinnerWidgetSnapshot {
        let tomorrow = calendar.date(byAdding: .day, value: 1, to: today) ?? today
        return DinnerWidgetSnapshot(days: [
            Day(dateKey: dateKey(for: today, calendar: calendar), dinners: [
                Dinner(name: "Brown Butter Tomato Pasta", emoji: "🍝", recipeServerID: nil, isMade: false)
            ]),
            Day(dateKey: dateKey(for: tomorrow, calendar: calendar), dinners: [
                Dinner(name: "Crispy Tofu Rice Bowls", emoji: "🥢", recipeServerID: nil, isMade: false)
            ])
        ])
    }
}

#Preview("Small", as: .systemSmall) {
    TonightsDinnerWidget()
} timeline: {
    TonightsDinnerEntry(date: .now, state: .planned(.sample(today: .now)))
    TonightsDinnerEntry(date: .now, state: .planned(DinnerWidgetSnapshot(days: [])))
    TonightsDinnerEntry(date: .now, state: .unavailable)
}

#Preview("Medium", as: .systemMedium) {
    TonightsDinnerWidget()
} timeline: {
    TonightsDinnerEntry(date: .now, state: .planned(.sample(today: .now)))
    TonightsDinnerEntry(date: .now, state: .unavailable)
}
