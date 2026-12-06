import AppKit
import ChjaveAssistant
import Observation

/// What the person chose in the Settings window, kept between launches.
///
/// Every duration is picked from a short list, never typed. A value the
/// list does not know (a file edited by hand, an older version) falls back
/// to the default, which is how Chjave behaved before it had settings.
@MainActor
@Observable
final class SettingsModel {
    enum Appearance: String, CaseIterable {
        /// Light or dark, like the rest of the Mac.
        case system
        case light, dark
    }

    /// The choices offered, in seconds.
    static let idleLimits: [TimeInterval] = [60, 5 * 60, 10 * 60, 60 * 60]
    static let clipboardLifetimes: [TimeInterval] = [30, 45, 90]
    static let revealLifetimes: [TimeInterval] = [10, 30, 60]

    var appearance: Appearance {
        didSet {
            defaults.set(appearance.rawValue, forKey: Key.appearance)
            applyAppearance()
        }
    }

    /// The colour of selection and of the action about to happen.
    var accent: Accent {
        didSet {
            defaults.set(accent.rawValue, forKey: Key.accent)
            AccentChoice.shared.accent = accent
        }
    }

    /// The shortcut that opens the search panel from any app. Changed
    /// through `HotKeyModel`, which asks macOS first.
    var hotKey: HotKey {
        didSet {
            defaults.set(hotKey.keyCode, forKey: Key.hotKeyCode)
            defaults.set(hotKey.modifiers, forKey: Key.hotKeyModifiers)
        }
    }

    /// How long Chjave stays unlocked without being used.
    var idleLimit: TimeInterval {
        didSet { defaults.set(idleLimit, forKey: Key.idleLimit) }
    }

    /// Whether Chjave locks when the Mac sleeps, its screen turns off or
    /// its session locks.
    var locksOnSleep: Bool {
        didSet { defaults.set(locksOnSleep, forKey: Key.locksOnSleep) }
    }

    /// How long a password stays in the clipboard.
    var clipboardLifetime: TimeInterval {
        didSet { defaults.set(clipboardLifetime, forKey: Key.clipboardLifetime) }
    }

    /// How long a password stays in clear before it masks itself.
    var revealLifetime: TimeInterval {
        didSet { defaults.set(revealLifetime, forKey: Key.revealLifetime) }
    }

    /// The service the assistant asks: "anthropic". See `Providers`.
    var assistantProvider: String {
        didSet { defaults.set(assistantProvider, forKey: Key.assistantProvider) }
    }

    /// The model the assistant asks, by the provider's own name for it.
    var assistantModel: String {
        didSet { defaults.set(assistantModel, forKey: Key.assistantModel) }
    }

    /// What leaves the Mac with the sentence: see `Sharing`.
    var assistantSharing: Sharing {
        didSet { defaults.set(assistantSharing.rawValue, forKey: Key.assistantSharing) }
    }

    private let defaults: UserDefaults

    private enum Key {
        static let appearance = "appearance"
        static let accent = "accent"
        static let hotKeyCode = "hotKey.keyCode"
        static let hotKeyModifiers = "hotKey.modifiers"
        static let idleLimit = "lock.idleLimit"
        static let locksOnSleep = "lock.onSleep"
        static let clipboardLifetime = "clipboard.lifetime"
        static let revealLifetime = "reveal.lifetime"
        static let assistantProvider = "assistant.provider"
        static let assistantModel = "assistant.model"
        static let assistantSharing = "assistant.sharing"
    }

    init() {
        var defaults = UserDefaults.standard
        #if DEBUG
            // Automated checks keep their choices apart from yours.
            if let suite = ProcessInfo.processInfo.environment["CHJAVE_DEFAULTS_SUITE"],
                let own = UserDefaults(suiteName: suite)
            {
                defaults = own
            }
        #endif
        self.defaults = defaults

        /// The stored duration if it is one of `choices`, else `standard`.
        func duration(_ key: String, among choices: [TimeInterval], standard: TimeInterval) -> TimeInterval {
            let stored = defaults.double(forKey: key)
            return choices.contains(stored) ? stored : standard
        }
        appearance = defaults.string(forKey: Key.appearance).flatMap(Appearance.init) ?? .system
        let accent = defaults.string(forKey: Key.accent).flatMap(Accent.init) ?? .standard
        self.accent = accent
        AccentChoice.shared.accent = accent
        if defaults.object(forKey: Key.hotKeyCode) != nil, defaults.object(forKey: Key.hotKeyModifiers) != nil {
            hotKey = HotKey(
                keyCode: defaults.integer(forKey: Key.hotKeyCode), modifiers: defaults.integer(forKey: Key.hotKeyModifiers))
        } else {
            hotKey = .standard
        }
        idleLimit = duration(Key.idleLimit, among: Self.idleLimits, standard: 10 * 60)
        locksOnSleep = defaults.object(forKey: Key.locksOnSleep) as? Bool ?? true
        clipboardLifetime = duration(Key.clipboardLifetime, among: Self.clipboardLifetimes, standard: 45)
        revealLifetime = duration(Key.revealLifetime, among: Self.revealLifetimes, standard: 10)
        // Checked against what the providers offer by `AssistantModel`.
        assistantProvider = defaults.string(forKey: Key.assistantProvider) ?? "anthropic"
        assistantModel = defaults.string(forKey: Key.assistantModel) ?? ""
        // The folders by default: enough to follow them, no account named.
        assistantSharing = defaults.string(forKey: Key.assistantSharing).flatMap(Sharing.init) ?? .folders
    }

    /// Gives every window of Chjave the chosen look. Nil lets macOS decide.
    func applyAppearance() {
        NSApplication.shared.appearance =
            switch appearance {
            case .system: nil
            case .light: NSAppearance(named: .aqua)
            case .dark: NSAppearance(named: .darkAqua)
            }
    }
}
