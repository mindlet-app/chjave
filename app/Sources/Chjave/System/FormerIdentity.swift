import Foundation

/// Chjave was `app.mindlet.chjave` until version 0.6, before it had a domain
/// of its own. macOS files the settings and the keys of an app under that
/// name: what was there follows. The keys do in `Keychain`.
enum FormerIdentity {
    static let id = "app.mindlet.chjave"

    /// Moves the settings to the name of today. Once: nothing is left under
    /// the former one. To do before anything reads a setting.
    static func moveSettings(from former: String = id, to defaults: UserDefaults = .standard) {
        guard let settings = defaults.persistentDomain(forName: former) else { return }
        for (key, value) in settings {
            defaults.set(value, forKey: key)
        }
        defaults.removePersistentDomain(forName: former)
    }
}
