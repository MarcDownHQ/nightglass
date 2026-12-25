import Foundation
import StoreKit

typealias Report = @convention(c) (UnsafePointer<CChar>) -> Void

enum AccessError: Error { case unavailable }

struct Verification {
    var purchase = true
    var trial = true

    func confirmed(paid: Bool) -> Bool { paid ? purchase : trial }
}

/// App Store purchases and the App Store's own trial product. `access.rs` decides what they allow.
@MainActor
final class Access {
    static let shared = Access()
    static let week: Int64 = 7 * 86400
    let productID = "dev.marcdown.nightglass.mac.playback"
    let trialID = "dev.marcdown.nightglass.mac.trial"
    var report: Report?
    var busy = false
    var status = "ready"
    var started: Int64?
    /// The transaction Apple signed, which the licence service turns into a key.
    var receipt: String?
    var price: String?
    var trial: Product?
    var product: Product?
    var updates: Task<Void, Never>?
    var revision = 0
    var owned: Bool { receipt != nil }

    static func message(owned: Bool, started: Int64?, status: String, busy: Bool, price: String?, receipt: String?, canTrial: Bool) -> [String: Any] {
        var message: [String: Any] = [
            "access": owned ? "owned" : started == nil ? "available" : "trial",
            "ends": started.map { ($0 + week) * 1000 } ?? 0,
            "status": status, "busy": busy, "canTrial": canTrial,
        ]
        message["price"] = price
        message["receipt"] = receipt
        return message
    }

    func publish() {
        let message = Self.message(owned: owned, started: started, status: status, busy: busy, price: price,
                                   receipt: receipt, canTrial: trial != nil && product != nil)
        if let data = try? JSONSerialization.data(withJSONObject: message), let report {
            String(decoding: data, as: UTF8.self).withCString(report)
        }
    }

    func run(_ action: String) async {
        if busy { publish(); return }
        busy = true
        defer {
            busy = false
            publish()
        }
        status = "ready"
        if action != "status" { publish() }
        do { try await store(action) } catch { status = "error" }
    }

    func receive(_ transaction: Transaction) async {
        guard [productID, trialID].contains(transaction.productID), transaction.productType == .nonConsumable else { return }
        for delay: UInt64 in [0, 1, 3] {
            if delay > 0 { try? await Task.sleep(nanoseconds: delay * 1_000_000_000) }
            status = "ready"
            if let result = await refresh(), result.confirmed(paid: transaction.productID == productID) {
                let delivered = transaction.productID == productID ? owned : started != nil
                if delivered == (transaction.revocationDate == nil) {
                    publish()
                    await transaction.finish()
                    return
                }
            }
        }
        status = "error"
        publish()
    }

    @discardableResult
    func refresh() async -> Verification? {
        revision += 1
        let initial = revision
        let purchase = await Transaction.currentEntitlement(for: productID)
        let start = await Transaction.currentEntitlement(for: trialID)
        guard initial == revision else { return nil }
        var result = Verification()
        receipt = nil
        started = nil
        if case .verified(let transaction) = purchase {
            if transaction.revocationDate == nil && transaction.productType == .nonConsumable { receipt = purchase?.jwsRepresentation }
        } else if case .unverified = purchase {
            result.purchase = false
            status = "error"
        }
        if case .verified(let transaction) = start {
            if transaction.revocationDate == nil && transaction.productType == .nonConsumable {
                started = Int64(transaction.originalPurchaseDate.timeIntervalSince1970)
            }
        } else if case .unverified = start {
            result.trial = false
            status = "error"
        }
        return result
    }

    func listen() {
        guard updates == nil else { return }
        updates = Task {
            for await result in Transaction.updates {
                switch result {
                case .verified(let transaction): await receive(transaction)
                case .unverified(let transaction, _):
                    if [productID, trialID].contains(transaction.productID) {
                        await refresh()
                        status = "error"
                        publish()
                    }
                }
            }
        }
    }

    func store(_ action: String) async throws {
        listen()
        switch action {
        case "buy", "trial":
            guard !owned, let product else { throw AccessError.unavailable }
            let item: Product
            if action == "trial" {
                guard started == nil, let trial, trial.price == 0 else { throw AccessError.unavailable }
                item = trial
            } else {
                item = product
            }
            let initial = revision
            switch try await item.purchase() {
            case .success(.verified(let transaction)): await receive(transaction)
            case .userCancelled: break
            case .pending: if revision == initial { status = "pending" }
            default: throw AccessError.unavailable
            }
        case "restore", "status":
            if action == "restore" { try await AppStore.sync() }
            await refresh()
            if !owned && action == "restore" && status == "ready" { status = "missing" }
            if product == nil || trial == nil {
                publish()
                let products = try await Product.products(for: [productID, trialID])
                product = products.first { $0.id == productID && $0.type == .nonConsumable && $0.price > 0 }
                trial = products.first { $0.id == trialID && $0.type == .nonConsumable && $0.price == 0 }
                price = product?.displayPrice
                if !owned && (product == nil || (trial == nil && started == nil)) { throw AccessError.unavailable }
            }
        default: throw AccessError.unavailable
        }
    }
}

@_cdecl("nightglass_access")
func nightglassAccess(_ operation: UnsafePointer<CChar>, _ report: @escaping Report) {
    let action = String(cString: operation)
    Task { @MainActor in
        let access = Access.shared
        access.report = report
        await access.run(action)
    }
}
