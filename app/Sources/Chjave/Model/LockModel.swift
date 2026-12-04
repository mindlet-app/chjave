import AppKit
import LocalAuthentication
import Observation

/// Whether Chjave agrees to decrypt right now.
///
/// Locked at launch, after ten minutes without use, and when the Mac goes
/// to sleep or its screen locks. Unlocking is the system's own dialog:
/// Touch ID, Apple Watch, or the session password (LocalAuthentication).
///
/// This lock guards the app. The private key has its own, the passphrase,
/// which GnuPG asks for by itself.
@MainActor
@Observable
final class LockModel {
    private(set) var isLocked = true
    /// When Chjave locked itself. Nil when it has been locked since launch.
    private(set) var lockedSince: Date?

    /// How long Chjave stays unlocked without being used.
    static let idleLimit: TimeInterval = 10 * 60

    private var lastUse = Date.distantPast
    private var observers: [NSObjectProtocol] = []
    /// False when this Mac cannot ask at all (no password set): then there
    /// is nothing to lock with, and Chjave does not pretend.
    private let isAvailable: Bool
    /// True when a finger can unlock: the locked screen then says so.
    let usesBiometry = LAContext().canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: nil)

    init() {
        var available = LAContext().canEvaluatePolicy(.deviceOwnerAuthentication, error: nil)
        #if DEBUG
            // Lets automated checks run without a finger on the sensor.
            if ProcessInfo.processInfo.environment["CHJAVE_UNLOCKED"] == "1" { available = false }
        #endif
        isAvailable = available
        isLocked = available
        watchTheSystem()
    }

    /// Call before decrypting. Returns true if Chjave is, or just became,
    /// unlocked. Shows the system dialog when needed.
    func ensureUnlocked() async -> Bool {
        lockIfIdle()
        if isLocked {
            let context = LAContext()
            let reason = String(localized: .unlockReason)
            let granted = (try? await context.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: reason)) ?? false
            guard granted else { return false }
            isLocked = false
            lockedSince = nil
        }
        lastUse = .now
        return true
    }

    func lock() {
        guard isAvailable, !isLocked else { return }
        isLocked = true
        lockedSince = .now
    }

    /// Locks if the idle limit has passed. Cheap: call it when a window shows.
    func lockIfIdle() {
        if !isLocked, Date.now.timeIntervalSince(lastUse) > Self.idleLimit { lock() }
    }

    private func watchTheSystem() {
        let workspace = NSWorkspace.shared.notificationCenter
        for name in [NSWorkspace.willSleepNotification, NSWorkspace.screensDidSleepNotification] {
            observers.append(
                workspace.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                    MainActor.assumeIsolated { self?.lock() }
                })
        }
        // Posted by macOS when the screen locks. Not in any header, but stable for years.
        observers.append(
            DistributedNotificationCenter.default().addObserver(
                forName: Notification.Name("com.apple.screenIsLocked"), object: nil, queue: .main
            ) { [weak self] _ in
                MainActor.assumeIsolated { self?.lock() }
            })
    }
}
