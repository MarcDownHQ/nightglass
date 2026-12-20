import Foundation
import Security
#if APP_STORE
import StoreKit
#else
import AppKit
#endif

enum AccessError: Error { case storage, unavailable, invalid }

struct License: Codable {
    static let week: Int64 = 7 * 86400
    var started: Int64?
    var key: String?

    mutating func start(at now: Int64) {
        if started == nil { started = now }
    }

    func access(at now: Int64, owned: Bool) -> String {
        if owned { return "owned" }
        guard let started else { return "available" }
        return now >= started && now < started + Self.week ? "trial" : "expired"
    }
}

struct Vault {
    let service: String
    var query: [String: Any] {
        [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service,
         kSecAttrAccount as String: "playback"]
    }

    func load() throws -> License {
        var result: CFTypeRef?
        var attributes = query
        attributes[kSecReturnData as String] = true
        let status = SecItemCopyMatching(attributes as CFDictionary, &result)
        if status == errSecItemNotFound { return License() }
        guard status == errSecSuccess, let data = result as? Data else { throw AccessError.storage }
        return try JSONDecoder().decode(License.self, from: data)
    }

    func save(_ value: License) throws {
        let data = [kSecValueData as String: try JSONEncoder().encode(value)]
        let status = SecItemUpdate(query as CFDictionary, data as CFDictionary)
        if status == errSecItemNotFound {
            guard SecItemAdd(query.merging(data) { _, rhs in rhs } as CFDictionary, nil) == errSecSuccess
                else { throw AccessError.storage }
        } else if status != errSecSuccess { throw AccessError.storage }
    }
}

typealias Report = @convention(c) (UnsafePointer<CChar>) -> Void

@MainActor
final class Access {
    static let shared = Access()
    var report: Report?
    var license = License()
    var owned = false
    var busy = false
    var loaded = false
    var price: String?
    var status = "ready"
    var clock: Task<Void, Never>?
    var now: Int64 { Int64(Date().timeIntervalSince1970) }
    #if APP_STORE
    let channel = "apple"
    let productID = "dev.marcdown.nightglass.mac.playback"
    let trialID = "dev.marcdown.nightglass.mac.trial"
    var trial: Product?
    var product: Product?
    var updates: Task<Void, Never>?
    var revision = 0
    #else
    let channel = "direct"
    #if SANDBOX
    let base = "https://nightglass-sandbox.marcdown.dev/mac/"
    #else
    let base = "https://nightglass.marcdown.dev/mac/"
    #endif
    #endif
    var vault: Vault {
        #if SANDBOX
        return Vault(service: "dev.marcdown.nightglass.playback.sandbox")
        #else
        return Vault(service: "dev.marcdown.nightglass.playback." + channel)
        #endif
    }

    func publish() {
        let state = license.access(at: now, owned: owned)
        var message: [String: Any] = ["channel": channel, "access": state, "status": status, "busy": busy,
                                      "ends": license.started.map { ($0 + License.week) * 1000 } ?? 0]
        message["price"] = price
        #if APP_STORE
        message["canTrial"] = trial != nil && product != nil
        #endif
        if let data = try? JSONSerialization.data(withJSONObject: message), let report {
            String(decoding: data, as: UTF8.self).withCString(report)
        }
        clock?.cancel()
        if state == "trial", let start = license.started {
            let seconds = min(60, max(1, start + License.week - now))
            clock = Task {
                try? await Task.sleep(for: .seconds(seconds))
                if !Task.isCancelled { self.publish() }
            }
        }
    }

    func save(_ next: License) throws {
        try vault.save(next)
        license = next
    }

    func run(_ action: String, key: String) async {
        if busy { publish(); return }
        busy = true
        defer { busy = false; publish() }
        do {
            #if APP_STORE
            loaded = true
            status = "ready"
            try await store(action)
            #else
            if !loaded {
                license = try vault.load()
                loaded = true
            }
            if action == "trial" {
                status = "ready"
                if !owned && license.started == nil {
                    var next = license
                    next.start(at: now)
                    try save(next)
                }
                return
            }
            status = "ready"
            try await direct(action, key: key)
            #endif
        } catch AccessError.invalid {
            status = "invalid"
        } catch {
            status = loaded ? "error" : "storage"
        }
    }

    #if APP_STORE
    func receive(_ transaction: Transaction) async {
        guard [productID, trialID].contains(transaction.productID), transaction.productType == .nonConsumable else { return }
        status = "ready"
        await refresh()
        publish()
        await transaction.finish()
    }

    func refresh() async {
        revision += 1
        let initial = revision
        let purchase = await Transaction.currentEntitlement(for: productID)
        let start = await Transaction.currentEntitlement(for: trialID)
        guard initial == revision else { return }
        owned = false
        license.started = nil
        if case .verified(let transaction) = purchase {
            owned = transaction.revocationDate == nil && transaction.productType == .nonConsumable
        } else if case .unverified = purchase {
            status = "error"
        }
        if case .verified(let transaction) = start, transaction.revocationDate == nil, transaction.productType == .nonConsumable {
            license.started = Int64(transaction.originalPurchaseDate.timeIntervalSince1970)
        } else if case .unverified = start {
            status = "error"
        }
    }

    func store(_ action: String) async throws {
        if updates == nil {
            updates = Task {
                for await result in Transaction.updates {
                    if case .verified(let transaction) = result { await receive(transaction) }
                }
            }
        }
        switch action {
        case "buy", "trial":
            guard !owned, let product else { throw AccessError.unavailable }
            let item: Product
            if action == "trial" {
                guard license.started == nil, let trial, trial.price == 0 else { throw AccessError.unavailable }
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
                if !owned && (product == nil || (trial == nil && license.started == nil)) { throw AccessError.unavailable }
            }
        default: throw AccessError.unavailable
        }
    }
    #else
    static func validate(_ code: Int, _ data: Data) throws {
        if code == 403 && String(decoding: data, as: UTF8.self) == "invalid" { throw AccessError.invalid }
        guard code == 200, let result = try JSONSerialization.jsonObject(with: data) as? [String: String],
              result["product"] == "nightglass-mac" else { throw AccessError.unavailable }
    }

    func direct(_ action: String, key: String) async throws {
        price = "€4.99"
        if action == "buy" {
            guard !owned, let url = URL(string: base + "checkout"),
                  NSWorkspace.shared.open(url) else { throw AccessError.unavailable }
            status = "checkout"
            return
        }
        guard action == "status" || action == "activate" else { throw AccessError.unavailable }
        let stored = action == "status"
        guard let candidate = stored ? license.key : key, !candidate.isEmpty else { return }
        if stored { owned = true; publish() }
        var request = URLRequest(url: URL(string: base + "validate")!)
        request.httpMethod = "POST"
        request.timeoutInterval = 12
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try JSONEncoder().encode(["key": candidate])
        let (data, response) = try await URLSession(configuration: .ephemeral).data(for: request)
        do {
            try Self.validate((response as? HTTPURLResponse)?.statusCode ?? 0, data)
        } catch AccessError.invalid {
            if stored {
                owned = false
                var next = license
                next.key = nil
                try save(next)
            }
            throw AccessError.invalid
        }
        if !stored {
            var next = license
            next.key = candidate
            try save(next)
        }
        owned = true
    }
    #endif
}

@_cdecl("nightglass_access")
func nightglassAccess(_ operation: UnsafePointer<CChar>, _ value: UnsafePointer<CChar>, _ report: @escaping Report) {
    let action = String(cString: operation)
    let key = String(cString: value)
    Task { @MainActor in
        let access = Access.shared
        access.report = report
        await access.run(action, key: key)
    }
}
