import Foundation

/// What the person chose, kept in the app's defaults. Nothing secret here.
enum Preferences {
    /// The Git address of the store.
    static let remoteKey = "remote.url"
    /// The login, for a remote reached over HTTPS.
    static let httpsUserKey = "remote.httpsUser"
    /// How each space is reached: see `SpaceLogin`.
    static let spaceLoginsKey = "spaces.logins"
    /// Whether Face ID opens the vault, and AutoFill: in `shared`.
    static let faceIDKey = "lock.faceID"
    /// Seconds outside the app before the vault locks.
    static let lockDelayKey = "lock.delay"
    /// Seconds before iOS empties the clipboard after a copy.
    static let clipboardDelayKey = "clipboard.delay"
    /// The entries someone else edited since the keys were last open: what is
    /// known of their site may be old.
    static let toLearnKey = "autofill.toLearn"

    /// What AutoFill reads as well. What was chosen before it existed is
    /// copied there once. Unsafe in name only: Apple documents UserDefaults as
    /// safe from any thread.
    nonisolated(unsafe) static let shared: UserDefaults = {
        guard AppGroup.isAvailable, let shared = UserDefaults(suiteName: AppGroup.id) else { return .standard }
        if shared.object(forKey: faceIDKey) == nil, let chosen = UserDefaults.standard.object(forKey: faceIDKey) {
            shared.set(chosen, forKey: faceIDKey)
        }
        return shared
    }()

    static let lockDelays = [0, 60, 300, 900]
    static let clipboardDelays = [30, 60, 90, 180]

    static var remote: String {
        get { UserDefaults.standard.string(forKey: remoteKey) ?? "" }
        set { UserDefaults.standard.set(newValue, forKey: remoteKey) }
    }

    static var httpsUser: String {
        get { UserDefaults.standard.string(forKey: httpsUserKey) ?? "" }
        set { UserDefaults.standard.set(newValue, forKey: httpsUserKey) }
    }

    static var faceID: Bool {
        get { shared.bool(forKey: faceIDKey) }
        set { shared.set(newValue, forKey: faceIDKey) }
    }

    static var toLearn: [String] {
        get { UserDefaults.standard.stringArray(forKey: toLearnKey) ?? [] }
        set { UserDefaults.standard.set(newValue, forKey: toLearnKey) }
    }

    static var lockDelay: Int {
        UserDefaults.standard.object(forKey: lockDelayKey) as? Int ?? 60
    }

    static var clipboardDelay: Int {
        UserDefaults.standard.object(forKey: clipboardDelayKey) as? Int ?? 60
    }

    /// Back to the first launch. The addresses and logins of the repositories
    /// can stay.
    static func reset(keepingAccess: Bool) {
        let access = keepingAccess ? [] : [remoteKey, httpsUserKey, spaceLoginsKey]
        for key in access + [faceIDKey, lockDelayKey, clipboardDelayKey, toLearnKey] {
            UserDefaults.standard.removeObject(forKey: key)
        }
        shared.removeObject(forKey: faceIDKey)
    }
}
