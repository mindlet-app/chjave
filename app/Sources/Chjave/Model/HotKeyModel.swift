import Foundation
import Observation

/// The shortcut that opens the search panel from any app, and whether
/// macOS let Chjave have it.
@MainActor
@Observable
final class HotKeyModel {
    /// False when the shortcut could not be taken: another app, or macOS
    /// itself, already answers it.
    private(set) var isFree = true

    private let settings: SettingsModel
    @ObservationIgnored private var registration: GlobalHotKey?
    @ObservationIgnored private var action: () -> Void = {}

    init(settings: SettingsModel) {
        self.settings = settings
    }

    var current: HotKey { settings.hotKey }

    /// Takes the chosen shortcut, at launch. `action` runs at each press.
    func start(action: @escaping () -> Void) {
        self.action = action
        registration = register(current)
        isFree = registration != nil
        if !isFree { NSLog("Chjave: \(current.label) is not available, something else holds it.") }
    }

    /// Replaces the shortcut. Returns false, and keeps the one in place,
    /// when the new one cannot be taken.
    func change(to hotKey: HotKey) -> Bool {
        if hotKey == current, registration != nil { return true }
        guard let registration = register(hotKey) else { return false }
        self.registration?.unregister()
        self.registration = registration
        settings.hotKey = hotKey
        isFree = true
        return true
    }

    /// Lets go of the shortcut while another one is being recorded: pressed
    /// then, it must reach the recorder, not open the panel.
    func suspend() {
        registration?.unregister()
        registration = nil
    }

    /// Takes the shortcut again after `suspend`.
    func resume() {
        guard registration == nil else { return }
        registration = register(current)
        isFree = registration != nil
    }

    private func register(_ hotKey: HotKey) -> GlobalHotKey? {
        guard !GlobalHotKey.isUsedBySystem(key: hotKey.keyCode, modifiers: hotKey.modifiers) else { return nil }
        return GlobalHotKey(key: hotKey.keyCode, modifiers: hotKey.modifiers) { [weak self] in self?.action() }
    }
}
