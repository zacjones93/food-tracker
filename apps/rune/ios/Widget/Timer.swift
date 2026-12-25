import AlarmKit
import Foundation
import SwiftUI

// Rust calls these from a worker thread. Results: 0 done, 1 denied, 2 unsupported, 3 failed.

private func alarmID(_ bytes: UnsafePointer<UInt8>) -> UUID {
    UUID(uuid: UnsafeRawPointer(bytes).loadUnaligned(as: uuid_t.self))
}

private func string(_ bytes: UnsafePointer<UInt8>, _ count: Int) -> String {
    String(decoding: UnsafeBufferPointer(start: bytes, count: count), as: UTF8.self)
}

private final class TimerResult: @unchecked Sendable {
    var code: Int32 = 3
}

@_cdecl("ladle_start_timer")
func startTimer(
    _ id: UnsafePointer<UInt8>, _ seconds: UInt32,
    _ recipe: UnsafePointer<UInt8>, _ recipeCount: Int,
    _ link: UnsafePointer<UInt8>, _ linkCount: Int
) -> Int32 {
    guard #available(iOS 26.0, *) else { return 2 }
    let id = alarmID(id)
    let recipe = string(recipe, recipeCount)
    let link = string(link, linkCount)
    let result = TimerResult()
    let done = DispatchSemaphore(value: 0)
    Task.detached {
        defer { done.signal() }
        do {
            guard try await AlarmManager.shared.requestAuthorization() == .authorized else {
                result.code = 1
                return
            }
            let title: LocalizedStringResource = recipe.isEmpty ? "Recipe timer" : "\(recipe)"
            let alert: AlarmPresentation.Alert
            if #available(iOS 26.1, *) {
                alert = .init(title: title)
            } else {
                alert = .init(
                    title: title,
                    stopButton: .init(text: "Stop", textColor: .white, systemImageName: "stop.fill")
                )
            }
            let attributes = AlarmAttributes(
                presentation: AlarmPresentation(alert: alert, countdown: .init(title: title)),
                metadata: RecipeTimer(recipe: recipe, recipeServerID: link.isEmpty ? nil : link),
                tintColor: Color(red: 0.72, green: 0.66, blue: 0.79)
            )
            _ = try await AlarmManager.shared.schedule(
                id: id,
                configuration: .timer(duration: TimeInterval(seconds), attributes: attributes)
            )
            result.code = 0
        } catch {
            NSLog("Could not start recipe timer: \(error)")
        }
    }
    done.wait()
    return result.code
}

@_cdecl("ladle_cancel_timer")
func cancelTimer(_ id: UnsafePointer<UInt8>) -> Int32 {
    guard #available(iOS 26.0, *) else { return 2 }
    let id = alarmID(id)
    do {
        try AlarmManager.shared.cancel(id: id)
        return 0
    } catch {
        // It may have finished between the last refresh and the tap.
        guard let alarms = try? AlarmManager.shared.alarms else { return 3 }
        return alarms.contains { $0.id == id } ? 3 : 0
    }
}

@_cdecl("ladle_active_timers")
func activeTimers(_ out: UnsafeMutablePointer<UInt8>, _ limit: Int) -> Int {
    guard #available(iOS 26.0, *), let alarms = try? AlarmManager.shared.alarms else { return 0 }
    let active = alarms.prefix(limit)
    for (index, alarm) in active.enumerated() {
        UnsafeMutableRawPointer(out).storeBytes(
            of: alarm.id.uuid, toByteOffset: index * 16, as: uuid_t.self
        )
    }
    return active.count
}
