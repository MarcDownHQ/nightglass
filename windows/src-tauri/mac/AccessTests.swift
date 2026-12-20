import Foundation

@main
struct AccessTests {
    @MainActor static func main() throws {
        var record = License()
        let start: Int64 = 1234567890
        precondition(record.access(at: start, owned: false) == "available")
        record.start(at: start)
        record.start(at: start + 42)
        let end = start + 604800
        precondition(record.access(at: end - 1, owned: false) == "trial")
        precondition(record.access(at: end, owned: false) == "expired")
        precondition(record.recordExpiry(at: end))
        precondition(record.access(at: end - 120, owned: false) == "expired")
        precondition(record.access(at: start - 1, owned: false) == "expired")
        precondition(record.access(at: end, owned: true) == "owned")
        let data = try JSONEncoder().encode(record)
        let restored = try JSONDecoder().decode(License.self, from: data)
        precondition(restored.started == start)
        #if APP_STORE
        let result = Verification(purchase: true, trial: false)
        precondition(result.confirmed(paid: true))
        precondition(!result.confirmed(paid: false))
        precondition(Verification(purchase: false, trial: true).confirmed(paid: false))
        #else
        let suite = UUID().uuidString
        let defaults = UserDefaults(suiteName: suite)!
        defer { defaults.removePersistentDomain(forName: suite) }
        let rejected = Rejections(defaults: defaults, name: "test")
        rejected.reject("refunded")
        precondition(Rejections(defaults: defaults, name: "test").contains("refunded"))
        precondition(!rejected.contains("replacement"))
        precondition(!Rejections(defaults: defaults, name: "other").contains("refunded"))
        try Access.validate(200, Data(#"{"product":"nightglass-mac"}"#.utf8))
        for (code, body) in [(200, "{}"), (200, "wrong"), (500, ""), (403, "invalid"), (403, "temporary")] {
            do {
                try Access.validate(code, Data(body.utf8))
                fatalError("accepted invalid response")
            } catch AccessError.invalid {
                precondition(code == 403 && body == "invalid")
            } catch {
                precondition(body != "invalid")
            }
        }
        #endif
    }
}
