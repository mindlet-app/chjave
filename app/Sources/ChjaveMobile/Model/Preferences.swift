import Foundation

/// What the person chose, kept in the app's defaults. Nothing secret here.
enum Preferences {
    /// The Git address of the store.
    static let remoteKey = "remote.url"
    /// The login, for a remote reached over HTTPS.
    static let httpsUserKey = "remote.httpsUser"
    /// How each space is reached: see `SpaceLogin`.
    static let spaceLoginsKey = "spaces.logins"
    /// Whether Face ID opens the vault.
    static let faceIDKey = "lock.faceID"
    /// Seconds outside the app before the vault locks.
    static let lockDelayKey = "lock.delay"
    /// Seconds before iOS empties the clipboard after a copy.
    static let clipboardDelayKey = "clipboard.delay"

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

    static var spaceLogins: [SpaceLogin] {
        get {
            UserDefaults.standard.data(forKey: spaceLoginsKey)
                .flatMap { try? JSONDecoder().decode([SpaceLogin].self, from: $0) } ?? []
        }
        set { UserDefaults.standard.set(try? JSONEncoder().encode(newValue), forKey: spaceLoginsKey) }
    }

    static var faceID: Bool {
        get { UserDefaults.standard.bool(forKey: faceIDKey) }
        set { UserDefaults.standard.set(newValue, forKey: faceIDKey) }
    }

    static var lockDelay: Int {
        UserDefaults.standard.object(forKey: lockDelayKey) as? Int ?? 60
    }

    static var clipboardDelay: Int {
        UserDefaults.standard.object(forKey: clipboardDelayKey) as? Int ?? 60
    }

    static func reset() {
        for key in [remoteKey, httpsUserKey, spaceLoginsKey, faceIDKey, lockDelayKey, clipboardDelayKey] {
            UserDefaults.standard.removeObject(forKey: key)
        }
    }
}
