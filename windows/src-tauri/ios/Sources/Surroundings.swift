import UIKit
import WebKit

/// What iOS does around the page: its keyboard, the swipe from the left edge and the text size picked in Settings.
final class Surroundings: NSObject, UIGestureRecognizerDelegate {
    private weak var webview: WKWebView?
    private var scrolling: NSKeyValueObservation?

    init(_ webview: WKWebView) {
        self.webview = webview
        super.init()
        let swipe = UIScreenEdgePanGestureRecognizer(target: self, action: #selector(swiped))
        swipe.edges = .left
        swipe.delegate = self
        webview.addGestureRecognizer(swipe)
        // The page makes room for the keyboard itself: WebKit would slide it whole under the status bar.
        scrolling = webview.scrollView.observe(\.contentOffset) { scroll, _ in
            if scroll.contentOffset != .zero { scroll.contentOffset = .zero }
        }
        let center = NotificationCenter.default
        center.addObserver(self, selector: #selector(keyboardMoved), name: UIResponder.keyboardWillChangeFrameNotification, object: nil)
        center.addObserver(self, selector: #selector(textResized), name: UIContentSizeCategory.didChangeNotification, object: nil)
    }

    /// Past the largest of the ordinary sizes, rows and buttons no longer hold their text.
    static var textScale: Double {
        min(1.35, max(0.9, Double(UIFontMetrics(forTextStyle: .body).scaledValue(for: 100)) / 100))
    }

    private func call(_ hook: String, _ argument: String = "") {
        webview?.evaluateJavaScript("window.\(hook)?.(\(argument))")
    }

    @objc private func swiped(_ swipe: UIScreenEdgePanGestureRecognizer) {
        guard swipe.state == .ended,
              swipe.translation(in: webview).x > 70 || swipe.velocity(in: webview).x > 500 else { return }
        call("__ngBack")
    }

    func gestureRecognizer(_ gesture: UIGestureRecognizer, shouldBeRequiredToFailBy other: UIGestureRecognizer) -> Bool { true }

    @objc private func keyboardMoved(_ notification: Notification) {
        guard let view = webview, let window = view.window,
              let end = (notification.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? NSValue)?.cgRectValue else { return }
        let covered = view.bounds.intersection(view.convert(end, from: window.screen.coordinateSpace))
        // One floating over an iPad's screen leaves the page as it is.
        let docked = !covered.isEmpty && covered.maxY >= view.bounds.maxY
        call("__ngKeyboard", "\(Double(docked ? covered.height : 0))")
    }

    @objc private func textResized() {
        call("__ngTextScale", "\(Surroundings.textScale)")
    }
}
