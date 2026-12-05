import Observation
import ServiceManagement

/// Whether macOS opens Chjave when the session starts.
///
/// The answer belongs to the system: it is read from it each time, never
/// remembered here. The list is also in System Settings, where the person
/// can change it behind Chjave's back.
@MainActor
@Observable
final class LoginItem {
    enum State {
        case off, on
        /// Asked for, but macOS waits for a yes in System Settings.
        case needsApproval
    }

    private(set) var state = State.off
    /// Why the last change was refused.
    private(set) var failure: Failure?

    init() {
        refresh()
    }

    /// Reads the state again. Cheap: call it when a window shows.
    func refresh() {
        state =
            switch SMAppService.mainApp.status {
            case .enabled: .on
            case .requiresApproval: .needsApproval
            default: .off
            }
    }

    /// Adds Chjave to the apps macOS opens at login, or removes it.
    func set(_ wanted: Bool) {
        do {
            if wanted { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() }
            failure = nil
        } catch {
            failure = Failure(error)
        }
        refresh()
    }

    /// Opens the page of System Settings where login items are approved.
    func openSystemSettings() {
        SMAppService.openSystemSettingsLoginItems()
    }
}
