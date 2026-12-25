import Foundation

@main
struct AccessTests {
    @MainActor static func main() {
        func message(owned: Bool, started: Int64?) -> [String: Any] {
            Access.message(owned: owned, started: started, status: "ready", busy: false, price: "4,99 €", receipt: owned ? "jws" : nil, canTrial: true)
        }
        precondition(message(owned: false, started: nil)["access"] as? String == "available")
        let trial = message(owned: false, started: 1234567890)
        precondition(trial["access"] as? String == "trial")
        precondition(trial["ends"] as? Int64 == (1234567890 + 604800) * 1000)
        precondition(trial["receipt"] == nil)
        let paid = message(owned: true, started: 1234567890)
        precondition(paid["access"] as? String == "owned" && paid["receipt"] as? String == "jws")
        precondition(JSONSerialization.isValidJSONObject(paid))
        let result = Verification(purchase: true, trial: false)
        precondition(result.confirmed(paid: true) && !result.confirmed(paid: false))
        precondition(Verification(purchase: false, trial: true).confirmed(paid: false))
    }
}
