import Foundation
import WidgetKit

// Serialize writes so a slow update can never replace a newer household or logout.
private let updates = DispatchQueue(label: "com.wodsmith.listtoladle.dinner", qos: .utility)

@_cdecl("ladle_publish_dinners")
func publishDinners(_ bytes: UnsafePointer<UInt8>?, _ count: Int) {
    let data = bytes.map { Data(bytes: $0, count: count) }
    updates.async {
        let store = DinnerWidgetSnapshotStore.shared
        do {
            if let data {
                let snapshot = try JSONDecoder().decode(DinnerWidgetSnapshot.self, from: data)
                guard store.read() != .planned(snapshot) else { return }
                try store.write(snapshot)
            } else {
                try store.clear()
            }
            WidgetCenter.shared.reloadTimelines(ofKind: DinnerWidgetSnapshotStore.widgetKind)
        } catch {
            NSLog("Could not update dinner widget")
        }
    }
}
