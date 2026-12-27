import AVFoundation
import Tauri
import UIKit
import WebKit

private struct Events: Decodable { let channel: Channel }
private struct Play: Decodable {
    let url: URL
    let options: String
    let licenseUrl: String?
    let headers: [String: String]
    let tracks: [Sidecar]
}
private struct Sidecar: Decodable { let url: String }
private struct Place: Decodable { let x, y, w, h: CGFloat }
private struct Command: Decodable { let args: [String] }
private struct Setting: Decodable { let name, value: String }
private struct Seek: Decodable { let ms: Double }
private struct Rate: Decodable { let speed: Float }
private struct Link: Decodable { let url: URL }
private struct Orientation: Decodable { let on, landscape: Bool }
private struct Schedule: Decodable { let reminders: [Upcoming] }

final class PlayerPlugin: Plugin {
    private weak var webview: WKWebView?
    private let player = AVPlayer()
    private lazy var video = AVPlayerLayer(player: player)
    private var events: Channel?
    private var observations: [NSKeyValueObservation] = []
    private var notifications: [NSObjectProtocol] = []
    private var timer: Any?
    private var pausedTimer: Timer?
    private var speed: Float = 1
    private var finished = false
    private var surroundings: Surroundings?
    private let reminders = Reminders()
    private var landscape = false
    private var returned: NSObjectProtocol?

    override func load(webview: WKWebView) {
        self.webview = webview
        webview.isOpaque = false
        // Any colour of its own covers the video.
        webview.backgroundColor = .clear
        webview.superview?.backgroundColor = .black
        webview.scrollView.backgroundColor = .clear
        webview.scrollView.contentInsetAdjustmentBehavior = .never
        webview.layer.insertSublayer(video, at: 0)
        surroundings = Surroundings(webview)
        reminders.attach()
        returned = NotificationCenter.default.addObserver(forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in
            // iOS turns the app back upright behind the Home screen.
            if self?.landscape == true { self?.turn(.landscape) }
        }
    }

    @objc func setEvents(_ invoke: Invoke) throws {
        events = try invoke.parseArgs(Events.self).channel
        invoke.resolve()
    }

    @objc func device(_ invoke: Invoke) {
        DispatchQueue.main.async { invoke.resolve(["tv": false, "textScale": Surroundings.textScale]) }
    }

    @objc func place(_ invoke: Invoke) throws {
        let r = try invoke.parseArgs(Place.self)
        DispatchQueue.main.async {
            guard let view = self.webview else { return invoke.reject("No video view") }
            let scale = view.traitCollection.displayScale
            CATransaction.begin()
            CATransaction.setDisableActions(true)
            self.video.frame = CGRect(x: r.x / scale, y: r.y / scale, width: r.w / scale, height: r.h / scale)
            CATransaction.commit()
            invoke.resolve()
        }
    }

    @objc func holdReminders(_ invoke: Invoke) throws {
        reminders.hold(try invoke.parseArgs(Schedule.self).reminders) { invoke.resolve() }
    }

    private func property(_ name: String, _ value: Any) {
        events?.send(["event": "property", "name": name, "value": value] as JsonObject)
    }

    private func updateTime(_ item: AVPlayerItem) {
        let time = item.currentTime().seconds
        guard time.isFinite else { return }
        var event: JsonObject = ["event": "property", "name": "time-pos", "value": time]
        if let date = item.currentDate() { event["absolute"] = Int64(date.timeIntervalSince1970 * 1000) }
        events?.send(event)
        let duration = item.duration.seconds
        property("duration", duration.isFinite ? duration : 0)
        property("seekable", !item.seekableTimeRanges.isEmpty)
        if let range = item.seekableTimeRanges.first?.timeRangeValue, range.start.seconds.isFinite {
            property("cache-start", range.start.seconds)
        }
        updateEdge(item)
    }

    private func updateEdge(_ item: AVPlayerItem) {
        let ranges = [item.loadedTimeRanges.last, item.duration.isIndefinite ? item.seekableTimeRanges.last : nil]
        let ends = ranges.compactMap { $0?.timeRangeValue.end.seconds }.filter(\.isFinite)
        if let end = ends.max() { property("demuxer-cache-time", end) }
    }

    private func finish(_ item: AVPlayerItem, failed: Bool, because error: Error? = nil) {
        guard item === player.currentItem, !finished else { return }
        finished = true
        UIApplication.shared.isIdleTimerDisabled = false
        property("paused-for-cache", false)
        events?.send(["event": "end-file", "reason": failed ? "error" : "eof",
                      "error": failed ? reason(error ?? item.error) : nil] as JsonObject)
    }

    /// The cause under AVPlayer's "Cannot Open", in words `errors.ts` knows.
    private func reason(_ error: Error?) -> String {
        var causes: [NSError] = []
        var next = error as NSError?
        while let cause = next, causes.count < 8 {
            causes.append(cause)
            next = cause.userInfo[NSUnderlyingErrorKey] as? NSError
        }
        func any(_ domain: String, _ codes: [Int]) -> Bool {
            causes.contains { $0.domain == domain && codes.contains($0.code) }
        }
        let media = ["CoreMediaErrorDomain", NSOSStatusErrorDomain]
        if media.contains(where: { any($0, [-12938]) }) || any(NSURLErrorDomain, [NSURLErrorFileDoesNotExist]) { return "HTTP 404" }
        if media.contains(where: { any($0, [-12660]) }) || any(NSURLErrorDomain, [NSURLErrorUserAuthenticationRequired, NSURLErrorNoPermissionsToReadFile]) { return "HTTP 403" }
        if any(NSURLErrorDomain, [NSURLErrorTimedOut, NSURLErrorCannotFindHost, NSURLErrorCannotConnectToHost, NSURLErrorNotConnectedToInternet,
                                NSURLErrorNetworkConnectionLost, NSURLErrorResourceUnavailable]) {
            return "Connection failed"
        }
        if any(AVFoundationErrorDomain, [AVError.fileFormatNotRecognized.rawValue, AVError.decoderNotFound.rawValue]) {
            return "Unsupported stream"
        }
        return "Unable to play this stream."
    }

    private func stop() {
        observations.removeAll()
        notifications.forEach { NotificationCenter.default.removeObserver($0) }
        notifications.removeAll()
        if let timer { player.removeTimeObserver(timer) }
        timer = nil
        pausedTimer?.invalidate()
        pausedTimer = nil
        player.pause()
        player.replaceCurrentItem(with: nil)
        UIApplication.shared.isIdleTimerDisabled = false
        property("track-list", [])
        property("paused-for-cache", false)
    }

    private func start(_ request: Play) {
        finished = false
        speed = 1
        // Per-file options, written as mpv's: `start=93,aid=auto,sid=no`.
        let options = Dictionary(request.options.split(separator: ",").compactMap { option in
            option.firstIndex(of: "=").map { (String(option[..<$0]), String(option[option.index(after: $0)...])) }
        }, uniquingKeysWith: { $1 })
        let item = AVPlayerItem(url: request.url)
        player.replaceCurrentItem(with: item)
        observations.append(item.observe(\.status, options: [.initial, .new]) { [weak self] item, _ in
            DispatchQueue.main.async {
                guard let self, self.player.currentItem === item else { return }
                if item.status == .failed { self.finish(item, failed: true) }
                if item.status == .readyToPlay {
                    if options["sid"] == "no", let group = item.asset.mediaSelectionGroup(forMediaCharacteristic: .legible) {
                        item.select(nil, in: group)
                    }
                    self.property("width", item.presentationSize.width)
                    self.property("height", item.presentationSize.height)
                    self.updateTime(item)
                    self.reportTracks(item)
                }
            }
        })
        observations.append(player.observe(\.timeControlStatus, options: [.new]) { [weak self, weak item] player, _ in
            DispatchQueue.main.async {
                guard let self, let item, item === player.currentItem, !self.finished else { return }
                let status = player.timeControlStatus
                // The pause that ended the stream before is told late, once this one is asked to play.
                if status == .paused, player.rate != 0 { return }
                UIApplication.shared.isIdleTimerDisabled = status != .paused
                self.property("pause", status == .paused)
                self.property("paused-for-cache", status == .waitingToPlayAtSpecifiedRate)
                if status == .playing { self.events?.send(["event": "playback-restart"] as JsonObject) }
            }
        })
        for name in [AVPlayerItem.didPlayToEndTimeNotification, AVPlayerItem.failedToPlayToEndTimeNotification] {
            notifications.append(NotificationCenter.default.addObserver(forName: name, object: item, queue: .main) {
                [weak self, weak item] note in
                if let item {
                    self?.finish(item, failed: name == AVPlayerItem.failedToPlayToEndTimeNotification,
                                 because: note.userInfo?[AVPlayerItemFailedToPlayToEndTimeErrorKey] as? Error)
                }
            })
        }
        timer = player.addPeriodicTimeObserver(forInterval: CMTime(value: 1, timescale: 2), queue: .main) {
            [weak self, weak item] _ in
            if let self, let item, item === self.player.currentItem, !self.finished { self.updateTime(item) }
        }
        // The periodic observer rests while paused, when live goes on without the picture.
        pausedTimer = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self, weak item] _ in
            guard let self, let item, item === self.player.currentItem, !self.finished,
                  self.player.timeControlStatus == .paused, item.duration.isIndefinite else { return }
            self.updateEdge(item)
        }
        if let seconds = options["start"].flatMap(Double.init), seconds.isFinite, seconds > 0 {
            seek(to: seconds, exact: true)
        }
        player.play()
    }

    @objc func play(_ invoke: Invoke) {
        DispatchQueue.main.async {
            // The previous stream ends even when this one is refused.
            self.stop()
            guard let request = try? invoke.parseArgs(Play.self), request.licenseUrl == nil, request.headers.isEmpty,
                  ["http", "https"].contains(request.url.scheme) else { return invoke.reject("Unsupported stream") }
            guard request.tracks.isEmpty else {
                return invoke.reject("Separate audio or subtitle files are unavailable on iOS.")
            }
            do {
                try AVAudioSession.sharedInstance().setCategory(.playback, mode: .moviePlayback)
                try AVAudioSession.sharedInstance().setActive(true)
                self.start(request)
                invoke.resolve()
            } catch {
                invoke.reject("Audio session unavailable")
            }
        }
    }

    @objc func command(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(Command.self).args
        DispatchQueue.main.async {
            switch args.first {
            case "release", "stop":
                self.stop()
                try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
            case "cycle" where args.dropFirst().first == "pause":
                self.pause(self.player.timeControlStatus != .paused)
            case "seek":
                guard args.count > 1, let delta = Double(args[1]), delta.isFinite else { return invoke.reject("Invalid seek") }
                let mode = args.count > 2 ? args[2] : "relative"
                let absolute = mode.hasPrefix("absolute")
                let base = absolute ? 0 : self.player.currentTime().seconds
                guard base.isFinite else { return invoke.reject("No playback position") }
                self.seek(to: max(0, base + delta), exact: absolute || mode.contains("exact"))
            default: return invoke.reject("Unsupported player command")
            }
            invoke.resolve()
        }
    }

    /// Without zero tolerance, AVPlayer lands on a keyframe that can be seconds away.
    private func seek(to seconds: Double, exact: Bool) {
        let tolerance: CMTime = exact ? .zero : .positiveInfinity
        player.seek(to: CMTime(seconds: seconds, preferredTimescale: 600), toleranceBefore: tolerance, toleranceAfter: tolerance)
    }

    private func pause(_ paused: Bool) {
        if paused { player.pause() } else { player.rate = speed }
    }

    @objc func seekAbsolute(_ invoke: Invoke) throws {
        let ms = try invoke.parseArgs(Seek.self).ms
        DispatchQueue.main.async {
            guard let item = self.player.currentItem, item.currentDate() != nil,
                  item.seek(to: Date(timeIntervalSince1970: ms / 1000), completionHandler: nil) else {
                return invoke.reject("No absolute position in this stream.")
            }
            invoke.resolve()
        }
    }

    @objc func speed(_ invoke: Invoke) throws {
        let rate = try invoke.parseArgs(Rate.self).speed
        DispatchQueue.main.async {
            self.speed = rate
            if self.player.rate != 0 { self.player.rate = rate }
            invoke.resolve()
        }
    }

    private let groups: [(AVMediaCharacteristic, String)] = [(.audible, "audio"), (.legible, "sub")]

    private func reportTracks(_ item: AVPlayerItem) {
        var tracks: [JsonObject] = []
        for (characteristic, type) in groups {
            guard let group = item.asset.mediaSelectionGroup(forMediaCharacteristic: characteristic) else { continue }
            let active = item.currentMediaSelection.selectedMediaOption(in: group)
            for (index, option) in group.options.enumerated() {
                tracks.append(["id": index + 1, "type": type, "title": option.displayName,
                               "lang": option.extendedLanguageTag ?? "", "selected": active == option])
            }
        }
        property("track-list", tracks)
    }

    /// Applied by AVPlayer to this stream and the next ones, until a track is picked by hand. Empty: its own choice.
    private func prefer(_ language: String, for characteristic: AVMediaCharacteristic) {
        let criteria = language.isEmpty ? nil : AVPlayerMediaSelectionCriteria(
            preferredLanguages: [Locale.canonicalLanguageIdentifier(from: language)], preferredMediaCharacteristics: nil)
        player.setMediaSelectionCriteria(criteria, forMediaCharacteristic: characteristic)
    }

    @objc func set(_ invoke: Invoke) throws {
        let setting = try invoke.parseArgs(Setting.self)
        DispatchQueue.main.async {
            switch setting.name {
            case "pause": self.pause(setting.value == "yes")
            case "mute": self.player.isMuted = setting.value == "yes"
            case "volume": self.player.volume = min(1, max(0, (Float(setting.value) ?? 100) / 100))
            case "aid", "sid":
                let characteristic: AVMediaCharacteristic = setting.name == "aid" ? .audible : .legible
                if let item = self.player.currentItem, let group = item.asset.mediaSelectionGroup(forMediaCharacteristic: characteristic) {
                    if let id = Int(setting.value), id > 0, id <= group.options.count {
                        item.select(group.options[id - 1], in: group)
                    } else if setting.value == "no" && group.allowsEmptySelection {
                        item.select(nil, in: group)
                    } else if setting.value == "auto" {
                        item.selectMediaOptionAutomatically(in: group)
                    }
                    self.reportTracks(item)
                }
            case "alang": self.prefer(setting.value, for: .audible)
            case "slang": self.prefer(setting.value, for: .legible)
            case "stream-record": return invoke.reject("Recording unavailable on iOS")
            default: break
            }
            invoke.resolve()
        }
    }

    @objc func openUrl(_ invoke: Invoke) throws {
        let url = try invoke.parseArgs(Link.self).url
        guard ["http", "https"].contains(url.scheme) else { return invoke.reject("Invalid link") }
        open(url, invoke)
    }

    @objc func openSupport(_ invoke: Invoke) throws {
        let url = try invoke.parseArgs(Link.self).url
        guard url.absoluteString.hasPrefix("mailto:support@marcdown.dev?subject=Nightglass%20") else { return invoke.reject("Invalid support address") }
        open(url, invoke)
    }

    private func open(_ url: URL, _ invoke: Invoke) {
        DispatchQueue.main.async {
            UIApplication.shared.open(url) { opened in
                if opened { invoke.resolve() } else { invoke.reject("Unable to open link") }
            }
        }
    }

    @objc func immersive(_ invoke: Invoke) throws {
        let request = try invoke.parseArgs(Orientation.self)
        DispatchQueue.main.async {
            self.landscape = request.landscape
            self.turn(request.landscape ? .landscape : (request.on ? .all : .portrait))
            invoke.resolve()
        }
    }

    private func turn(_ mask: UIInterfaceOrientationMask) {
        guard #available(iOS 16, *), let scene = webview?.window?.windowScene else { return }
        scene.requestGeometryUpdate(.iOS(interfaceOrientations: mask)) { _ in }
    }
}

@_cdecl("init_nightglass_player")
public func initPlayer() -> Plugin {
    PlayerPlugin()
}
