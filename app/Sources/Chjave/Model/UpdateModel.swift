import AppKit
import Observation
@preconcurrency import Sparkle

/// New versions of Chjave itself, by Sparkle.
///
/// Once a day Sparkle reads the appcast attached to the latest release on
/// GitHub. A newer version is downloaded in the background, its signature
/// checked against the key in Info.plist, and installed when Chjave quits.
/// Chjave lives in the menu bar and rarely quits: so the menu and the
/// settings say an update is ready, and offer to restart now.
///
/// Sparkle never opens a window by itself while the person works elsewhere
/// (its "gentle reminders"): what it found waits in the menu bar until they
/// look.
@MainActor
@Observable
final class UpdateModel: NSObject {
    enum State: Equatable {
        case idle
        /// Found, not downloaded: the person decides (automatic install off).
        case available(version: String)
        /// Downloaded and checked: installed at the next quit, or now.
        case ready(version: String)
    }

    private(set) var state = State.idle
    /// False while a check runs, and in development builds.
    private(set) var canCheck = false
    private(set) var lastCheck: Date?
    /// Development builds never update: they are not what the feed lists.
    let isEnabled: Bool

    var checksAutomatically: Bool {
        didSet { controller?.updater.automaticallyChecksForUpdates = checksAutomatically }
    }

    var installsAutomatically: Bool {
        didSet { controller?.updater.automaticallyDownloadsUpdates = installsAutomatically }
    }

    @ObservationIgnored private var controller: SPUStandardUpdaterController?
    @ObservationIgnored private var installNow: (() -> Void)?
    @ObservationIgnored private var observation: NSKeyValueObservation?

    override init() {
        #if DEBUG
            isEnabled = ProcessInfo.processInfo.environment["CHJAVE_UPDATES"] == "1"
        #else
            isEnabled = true
        #endif
        checksAutomatically = true
        installsAutomatically = true
        super.init()
        guard isEnabled else { return }
        let controller = SPUStandardUpdaterController(
            startingUpdater: false, updaterDelegate: self, userDriverDelegate: self)
        self.controller = controller
        do {
            try controller.updater.start()
        } catch {
            // No key in Info.plist, a feed that is not https…: no updates,
            // and the settings say so.
            self.controller = nil
            return
        }
        let updater = controller.updater
        checksAutomatically = updater.automaticallyChecksForUpdates
        installsAutomatically = updater.automaticallyDownloadsUpdates
        lastCheck = updater.lastUpdateCheckDate
        canCheck = updater.canCheckForUpdates
        observation = updater.observe(\.canCheckForUpdates, options: [.new]) { [weak self] updater, _ in
            MainActor.assumeIsolated { self?.canCheck = updater.canCheckForUpdates }
        }
    }

    /// False when updates could not start: no key, a bad feed.
    var isWorking: Bool { controller != nil }

    /// "Check for updates": Sparkle's window says what it found. Also how
    /// an available update is shown and installed.
    func check() {
        guard let controller else { return }
        // A menu bar app is not in front: its window would open behind.
        NSApplication.shared.activate()
        controller.checkForUpdates(nil)
    }

    /// Quits, installs the update that is ready, opens Chjave again.
    func restart() {
        if let installNow {
            installNow()
        } else {
            check()
        }
    }

    /// What the menu and the settings offer: restart when ready, else show it.
    func act() {
        switch state {
        case .ready: restart()
        case .available, .idle: check()
        }
    }

    fileprivate func found(_ item: SUAppcastItem) {
        if case .ready = state { return }
        state = .available(version: item.displayVersionString)
    }

    fileprivate func ready(_ item: SUAppcastItem, install: @escaping () -> Void) {
        installNow = install
        state = .ready(version: item.displayVersionString)
    }

    fileprivate func finished() {
        lastCheck = controller?.updater.lastUpdateCheckDate
    }

    fileprivate func sessionEnded() {
        if case .available = state { state = .idle }
    }
}

// MARK: - Sparkle

// Sparkle calls its delegates on the main thread. The updater's delegate
// says so to Swift; the user driver's does not, hence `assumeIsolated`.

extension UpdateModel: SPUUpdaterDelegate {
    func updater(_ updater: SPUUpdater, didFindValidUpdate item: SUAppcastItem) {
        found(item)
    }

    func updater(
        _ updater: SPUUpdater, willInstallUpdateOnQuit item: SUAppcastItem,
        immediateInstallationBlock immediateInstallHandler: @escaping () -> Void
    ) -> Bool {
        ready(item, install: immediateInstallHandler)
        // True: Chjave says it is ready, Sparkle shows no window of its own.
        return true
    }

    func updater(_ updater: SPUUpdater, didFinishUpdateCycleFor updateCheck: SPUUpdateCheck, error: (any Error)?) {
        finished()
    }
}

extension UpdateModel: SPUStandardUserDriverDelegate {
    nonisolated var supportsGentleScheduledUpdateReminders: Bool { true }

    /// A check made in the background shows its window only if Chjave is in
    /// front; otherwise the menu bar says it, and waits.
    nonisolated func standardUserDriverShouldHandleShowingScheduledUpdate(
        _ update: SUAppcastItem, andInImmediateFocus immediateFocus: Bool
    ) -> Bool {
        immediateFocus
    }

    nonisolated func standardUserDriverWillHandleShowingUpdate(
        _ handleShowingUpdate: Bool, forUpdate update: SUAppcastItem, state: SPUUserUpdateState
    ) {
        MainActor.assumeIsolated { found(update) }
    }

    nonisolated func standardUserDriverWillFinishUpdateSession() {
        MainActor.assumeIsolated { sessionEnded() }
    }
}
