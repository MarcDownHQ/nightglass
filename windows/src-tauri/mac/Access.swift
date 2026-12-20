import Foundation
import Security
#if APP_STORE
import StoreKit
#else
import AppKit
import CryptoKit
#endif

enum AccessError: Error { case storage, unavailable, invalid }

struct License: Codable {
    static let week: Int64 = 7 * 86400
    var started: Int64?
    var key: String?
    var expiredStart: Int64?

    mutating func recordExpiry(at now: Int64) -> Bool {
        guard let started, expiredStart != started, now >= started + Self.week else { return false }
        expiredStart = started
        return true
    }

    mutating func start(at now: Int64) {
        if started == nil { started = now }
    }

    func access(at now: Int64, owned: Bool) -> String {
        if owned { return "owned" }
        guard let started else { return "available" }
        return expiredStart != started && now >= started && now < started + Self.week ? "trial" : "expired"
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

#if APP_STORE
struct Verification {
    var purchase = true
    var trial = true

    func confirmed(paid: Bool) -> Bool { paid ? purchase : trial }
}
#else
struct Rejections {
    let defaults: UserDefaults
    let name: String

    func reject(_ key: String) {
        defaults.set(Data(SHA256.hash(data: Data(key.utf8))), forKey: name)
    }

    func contains(_ key: String) -> Bool {
        defaults.data(forKey: name) == Data(SHA256.hash(data: Data(key.utf8)))
    }
}
#endif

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
    let launch = ContinuousClock.now
    let epoch = Int64(Date().timeIntervalSince1970)
    var now: Int64 { max(Int64(Date().timeIntervalSince1970), epoch + launch.duration(to: .now).components.seconds) }
    var unsaved = false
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
    var validation: Task<Void, Never>?
    var retrySeconds = 60
    var rejected: Rejections { Rejections(defaults: .standard, name: vault.service + ".rejected") }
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
        if license.recordExpiry(at: now) {
            #if APP_STORE
            UserDefaults.standard.set(license.expiredStart, forKey: "expiredAppleTrial")
            #else
            unsaved = true
            #endif
        }
        if unsaved {
            do { try save(license) } catch { status = "storage" }
        }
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
        do { try vault.save(next) } catch { throw AccessError.storage }
        license = next
        unsaved = false
    }

    func run(_ action: String, key: String) async {
        if busy { publish(); return }
        busy = true
        defer {
            busy = false
            publish()
            #if !APP_STORE
            scheduleValidation()
            #endif
        }
        do {
            #if APP_STORE
            loaded = true
            status = "ready"
            try await store(action)
            #else
            if !loaded {
                license = try vault.load()
                loaded = true
                if let cached = license.key, rejected.contains(cached) {
                    license.key = nil
                    unsaved = true
                }
                owned = license.key != nil
                if owned { publish() }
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
        } catch AccessError.storage {
            status = "storage"
        } catch AccessError.invalid {
            status = "invalid"
        } catch {
            status = loaded ? "error" : "storage"
        }
    }

    #if APP_STORE
    func receive(_ transaction: Transaction) async {
        guard [productID, trialID].contains(transaction.productID), transaction.productType == .nonConsumable else { return }
        for delay in [0, 1, 3] {
            if delay > 0 { try? await Task.sleep(for: .seconds(delay)) }
            status = "ready"
            if let result = await refresh(), result.confirmed(paid: transaction.productID == productID) {
                let delivered = transaction.productID == productID ? owned : license.started != nil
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
        owned = false
        license.started = nil
        license.expiredStart = (UserDefaults.standard.object(forKey: "expiredAppleTrial") as? NSNumber)?.int64Value
        if case .verified(let transaction) = purchase {
            owned = transaction.revocationDate == nil && transaction.productType == .nonConsumable
        } else if case .unverified = purchase {
            result.purchase = false
            status = "error"
        }
        if case .verified(let transaction) = start, transaction.revocationDate == nil, transaction.productType == .nonConsumable {
            license.started = Int64(transaction.originalPurchaseDate.timeIntervalSince1970)
        } else if case .unverified = start {
            result.trial = false
            status = "error"
        }
        return result
    }

    func store(_ action: String) async throws {
        if updates == nil {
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
    func scheduleValidation() {
        validation?.cancel()
        guard unsaved || (owned && license.key != nil) else { return }
        let failed = unsaved || status == "error"
        let delay = failed ? retrySeconds : 3600
        retrySeconds = failed ? min(3600, retrySeconds * 2) : 60
        validation = Task {
            try? await Task.sleep(for: .seconds(delay))
            if !Task.isCancelled { await run("status", key: "") }
        }
    }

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
                rejected.reject(candidate)
                owned = false
                license.key = nil
                unsaved = true
                try save(license)
            }
            throw AccessError.invalid
        }
        if !stored {
            var next = license
            next.key = candidate
            try save(next)
            if rejected.contains(candidate) { rejected.defaults.removeObject(forKey: rejected.name) }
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
