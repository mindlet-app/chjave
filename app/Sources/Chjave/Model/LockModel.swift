import AppKit
import ChjaveKit
import LocalAuthentication
import Observation

/// Whether Chjave agrees to decrypt right now.
///
/// Locked at launch, after a while without use, and when the Mac goes to
/// sleep or its screen locks. How long, and whether sleep counts, are
/// chosen in the settings. Unlocking is the system's own dialog: Touch ID,
/// Apple Watch, or the session password (LocalAuthentication).
///
/// This lock guards the app. The private key has its own, the passphrase,
/// which GnuPG asks for by itself.
@MainActor
@Observable
final class LockModel {
    private(set) var isLocked = true
    /// When Chjave locked itself. Nil when it has been locked since launch.
    private(set) var lockedSince: Date?

    private let settings: SettingsModel
    private var lastUse = Date.distantPast
    private var observers: [NSObjectProtocol] = []
    /// The system dialog on screen: whoever asks meanwhile waits for its answer.
    private var unlocking: Task<Bool, Never>?
    /// Waits for the idle limit, then locks. Nil while locked.
    private var idleWait: Task<Void, Never>?
    private var useMonitor: Any?
    /// False when this Mac cannot ask at all (no password set): then there
    /// is nothing to lock with, and Chjave does not pretend.
    private let isAvailable: Bool
    #if DEBUG
        /// For automated checks: locks like the real thing, but unlocking
        /// needs no finger. It notes, each time it is asked, whether Chjave
        /// was the app in front: that is what lets the real dialog take the
        /// finger at once.
        private let isPretend = ProcessInfo.processInfo.environment["CHJAVE_PRETEND_LOCK"] == "1"
        private(set) var askedWhileInFront: [Bool] = []
    #endif
    /// True when a finger can unlock: the locked screen then says so.
    let usesBiometry = LAContext().canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: nil)

    init(settings: SettingsModel) {
        self.settings = settings
        var available = LAContext().canEvaluatePolicy(.deviceOwnerAuthentication, error: nil)
        #if DEBUG
            // Lets automated checks run without a finger on the sensor.
            if ProcessInfo.processInfo.environment["CHJAVE_UNLOCKED"] == "1" { available = false }
            if isPretend { available = true }
        #endif
        isAvailable = available
        isLocked = available
        watchTheSystem()
        watchTheUse()
        followTheLimit()
    }

    /// False when there is nothing to lock: already locked, or this Mac
    /// cannot ask to unlock.
    var canLock: Bool { isAvailable && !isLocked }

    /// Call before decrypting. Returns true if Chjave is, or just became,
    /// unlocked. Shows the system dialog when needed.
    func ensureUnlocked() async -> Bool {
        lockIfIdle()
        if isLocked {
            let unlocking = unlocking ?? Task { await authenticate() }
            self.unlocking = unlocking
            let isAllowed = await unlocking.value
            self.unlocking = nil
            guard isAllowed else { return false }
            isLocked = false
            lockedSince = nil
        }
        lastUse = .now
        waitForIdle()
        return true
    }

    /// Shows the system dialog and waits for its answer.
    private func authenticate() async -> Bool {
        #if DEBUG
            if isPretend {
                askedWhileInFront.append(NSApplication.shared.isActive)
                try? await Task.sleep(for: .milliseconds(300))
                return true
            }
        #endif
        let reason = String(localized: .unlockReason)
        return (try? await LAContext().evaluatePolicy(.deviceOwnerAuthentication, localizedReason: reason)) ?? false
    }

    func lock() {
        guard isAvailable, !isLocked else { return }
        isLocked = true
        lockedSince = .now
        idleWait?.cancel()
        idleWait = nil
    }

    /// Locks if the idle limit has passed. Cheap: call it when a window shows.
    func lockIfIdle() {
        if !isLocked, Date.now.timeIntervalSince(lastUse) > settings.idleLimit { lock() }
    }

    /// Locks by itself once the limit has passed without use: nobody has to
    /// open a window for that. Each wake-up looks at the clock again, since
    /// Chjave may have been used meanwhile.
    private func waitForIdle() {
        guard idleWait == nil, isAvailable, !isLocked else { return }
        idleWait = Task { [weak self] in
            while let self, !Task.isCancelled, !isLocked {
                let left = settings.idleLimit - Date.now.timeIntervalSince(lastUse)
                if left <= 0 {
                    lock()
                    return
                }
                try? await Task.sleep(for: .seconds(left))
            }
        }
    }

    /// A shorter limit chosen in the settings counts from now on, not from
    /// the next use.
    private func followTheLimit() {
        follow(self) { _ = $0.settings.idleLimit } change: {
            $0.idleWait?.cancel()
            $0.idleWait = nil
            $0.waitForIdle()
        }
    }

    /// A key or a click in one of Chjave's windows is a use: typing a long
    /// note does not lock the window under your fingers.
    private func watchTheUse() {
        let uses: NSEvent.EventTypeMask = [.keyDown, .leftMouseDown, .rightMouseDown, .scrollWheel]
        useMonitor = NSEvent.addLocalMonitorForEvents(matching: uses) { [weak self] event in
            // AppKit hands events over on the main thread.
            MainActor.assumeIsolated {
                if let self, !self.isLocked { self.lastUse = .now }
            }
            return event
        }
    }

    private func watchTheSystem() {
        let workspace = NSWorkspace.shared.notificationCenter
        for name in [NSWorkspace.willSleepNotification, NSWorkspace.screensDidSleepNotification] {
            observers.append(
                workspace.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                    MainActor.assumeIsolated { self?.lockForSleep() }
                })
        }
        // Posted by macOS when the screen locks. Not in any header, but stable for years.
        observers.append(
            DistributedNotificationCenter.default().addObserver(
                forName: Notification.Name("com.apple.screenIsLocked"), object: nil, queue: .main
            ) { [weak self] _ in
                MainActor.assumeIsolated { self?.lockForSleep() }
            })
    }

    /// The Mac sleeps, its screen turns off or its session locks: lock too,
    /// unless the settings say otherwise.
    private func lockForSleep() {
        if settings.locksOnSleep { lock() }
    }
}
