import Foundation
import StoreKit
import UIKit

// Both directions copy their UTF-8 payload before returning across the ABI.
@_silgen_name("ladle_store_event")
private func sendEvent(_ bytes: UnsafePointer<UInt8>, _ length: Int)

@_cdecl("ladle_store_command")
func storeCommand(_ bytes: UnsafePointer<UInt8>, _ length: Int) {
    guard let command = try? JSONDecoder().decode(Command.self, from: Data(bytes: bytes, count: length)) else { return }
    Task { @MainActor in await Store.handle(command) }
}

private struct Command: Decodable, Sendable {
    struct Option: Decodable, Sendable {
        let title: String
        let selected: Bool?
        let destructive: Bool
    }
    let title: String?
    let items: [Option]?
    let action: String
    let generation: String
    let appAccountToken: UUID?
    let productIds: [String]?
    let id: String?
}

@MainActor private final class Store {
    private static var current: Store?

    private static func showMenu(_ command: Command) {
        func resolve(_ index: Int) {
            guard let data = try? JSONSerialization.data(withJSONObject: ["generation":command.generation, "menu":index]) else { return }
            data.withUnsafeBytes { buffer in
                if let bytes = buffer.bindMemory(to: UInt8.self).baseAddress { sendEvent(bytes, buffer.count) }
            }
        }
        let scene = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
            .first { $0.activationState == .foregroundActive }
        guard let root = scene?.windows.first(where: { $0.isKeyWindow })?.rootViewController,
            root.presentedViewController == nil else { resolve(-1); return }
        let sheet = UIAlertController(title: command.title, message: nil, preferredStyle: .actionSheet)
        for (index, item) in (command.items ?? []).enumerated() {
            let title = item.selected == true ? "✓  " + item.title : item.title
            sheet.addAction(UIAlertAction(title: title, style: item.destructive ? .destructive : .default) { _ in resolve(index) })
        }
        sheet.addAction(UIAlertAction(title: "Cancel", style: .cancel) { _ in resolve(-1) })
        if let popover = sheet.popoverPresentationController {
            popover.sourceView = root.view
            popover.sourceRect = CGRect(x: root.view.bounds.midX, y: root.view.bounds.midY, width: 1, height: 1)
            popover.permittedArrowDirections = []
        }
        root.present(sheet, animated: true)
    }
    private let generation: String
    private let token: UUID
    private let ids: [String]
    private var products: [Product] = []
    private var pending: [String: Transaction] = [:]
    private var listener: Task<Void, Never>?

    private init(_ command: Command, _ token: UUID) {
        self.generation = command.generation
        self.token = token
        self.ids = command.productIds ?? []
    }

    static func handle(_ command: Command) async {
        if command.action == "menu" {
            // A simulator scene can request its first menu before the window becomes key.
            #if targetEnvironment(simulator)
            if ProcessInfo.processInfo.environment["LADLE_PREVIEW"] == "week-menu" {
                try? await Task.sleep(nanoseconds: 900_000_000)
            }
            #endif
            showMenu(command)
            return
        }
        if command.action == "start", let token = command.appAccountToken {
            current?.listener?.cancel()
            let store = Store(command, token)
            current = store
            await store.start()
            return
        }
        guard let store = current, store.generation == command.generation else { return }
        switch command.action {
        case "stop":
            store.listener?.cancel()
            current = nil
        case "finish":
            await store.pending.removeValue(forKey: command.id ?? "")?.finish()
        case "retry":
            store.pending.removeValue(forKey: command.id ?? "")
        case "buy", "restore":
            await store.purchase(command)
        default: break
        }
    }

    private func emit(_ event: [String: Any]) {
        guard Store.current === self else { return }
        var object = event
        object["generation"] = generation
        guard let data = try? JSONSerialization.data(withJSONObject: object) else { return }
        data.withUnsafeBytes { buffer in
            if let bytes = buffer.bindMemory(to: UInt8.self).baseAddress { sendEvent(bytes, buffer.count) }
        }
    }

    private func start() async {
        listener = Task { [weak self] in
            for await verification in Transaction.updates {
                guard !Task.isCancelled else { break }
                _ = self?.submit(verification)
            }
        }
        for await verification in Transaction.unfinished { _ = submit(verification) }
        for await verification in Transaction.currentEntitlements { _ = submit(verification) }
        do {
            products = try await Product.products(for: ids).sorted { $0.price < $1.price }
            emit(["plans": products.map { product -> [String: String] in
                var price = product.displayPrice
                if let period = product.subscription?.subscriptionPeriod {
                    let unit: String
                    switch period.unit {
                    case .day: unit = "day"
                    case .week: unit = "week"
                    case .month: unit = "month"
                    case .year: unit = "year"
                    @unknown default: unit = "period"
                    }
                    price += period.value == 1 ? " per \(unit)" : " every \(period.value) \(unit)s"
                }
                return ["id": product.id, "name": product.displayName, "price": price, "description": product.description]
            }])
        } catch { emit(["error":error.localizedDescription]) }
    }

    private func submit(_ verification: VerificationResult<Transaction>) -> Bool {
        guard case .verified(let transaction) = verification else {
            emit(["error":"Apple could not verify this purchase."])
            return false
        }
        guard ids.contains(transaction.productID),
              transaction.appAccountToken == nil || transaction.appAccountToken == token else { return false }
        let id = String(transaction.id)
        if pending[id] == nil {
            pending[id] = transaction
            emit(["id":id, "signedTransaction":verification.jwsRepresentation])
        }
        return true
    }

    private func purchase(_ command: Command) async {
        do {
            if command.action == "restore" {
                try await AppStore.sync()
                var restored = false
                for await result in Transaction.currentEntitlements {
                    if submit(result) { restored = true }
                }
                if !restored { emit(["error":"No subscription was found for this Apple Account and team."]) }
                return
            }
            guard AppStore.canMakePayments, let product = products.first(where: { $0.id == command.id }) else {
                emit(["error":"Purchases are unavailable on this device."])
                return
            }
            switch try await product.purchase(options: [.appAccountToken(token)]) {
            case .success(let result):
                if !submit(result) { emit(["error":"This purchase could not be verified for your team."]) }
            case .pending: emit(["error":"Your purchase is awaiting approval."])
            case .userCancelled: emit(["cancelled":true])
            @unknown default: emit(["error":"Apple returned an unknown purchase status."])
            }
        } catch { emit(["error":error.localizedDescription]) }
    }
}
