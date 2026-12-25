import ActivityKit
import AlarmKit
import SwiftUI
import WidgetKit

/// The countdown on the Lock Screen and in the Dynamic Island. Tapping opens the recipe.
@available(iOS 26.0, *)
struct RecipeTimerActivity: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: AlarmAttributes<RecipeTimer>.self) { context in
            HStack(spacing: 12) {
                Image(systemName: "timer").font(.title2)
                Text(context.attributes.metadata?.recipe ?? "Recipe timer")
                    .font(.system(.headline, design: .serif))
                    .lineLimit(2)
                Spacer(minLength: 8)
                Countdown(mode: context.state.mode)
                    .font(.system(.title, design: .rounded, weight: .semibold))
            }
            .padding(16)
            .widgetURL(url(context.attributes))
        } dynamicIsland: { context in
            DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    Image(systemName: "timer").font(.title2)
                }
                DynamicIslandExpandedRegion(.trailing) {
                    Countdown(mode: context.state.mode).font(.title2.weight(.semibold))
                }
                DynamicIslandExpandedRegion(.bottom) {
                    Text(context.attributes.metadata?.recipe ?? "Recipe timer").lineLimit(1)
                }
            } compactLeading: {
                Image(systemName: "timer")
            } compactTrailing: {
                Countdown(mode: context.state.mode).frame(maxWidth: 56)
            } minimal: {
                Image(systemName: "timer")
            }
            .widgetURL(url(context.attributes))
        }
    }

    private func url(_ attributes: AlarmAttributes<RecipeTimer>) -> URL? {
        attributes.metadata?.recipeServerID.flatMap(TonightsDinnerContent.recipeURL(serverID:))
    }
}

@available(iOS 26.0, *)
private struct Countdown: View {
    let mode: AlarmPresentationState.Mode

    var body: some View {
        Group {
            switch mode {
            case let .countdown(countdown):
                Text(timerInterval: countdown.startDate...max(countdown.startDate, countdown.fireDate))
            case .paused:
                Text("Paused")
            case .alert:
                Text("Done")
            @unknown default:
                Text("Timer")
            }
        }
        .monospacedDigit()
        .multilineTextAlignment(.trailing)
    }
}
