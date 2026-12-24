import BackgroundTasks
import SwiftUI

/// Chjave on the iPhone: the same `pass` store as the Mac, read and synced
/// with OpenPGP and Git in this process.
@main
struct ChjaveMobileApp: App {
    /// The identifier of the refresh iOS grants now and then: declared in
    /// Info.plist, under `BGTaskSchedulerPermittedIdentifiers`.
    nonisolated static let refresh = "app.mindlet.chjave.refresh"

    @State private var vault = VaultModel()
    @Environment(\.scenePhase) private var scenePhase

    var body: some Scene {
        WindowGroup {
            RootView()
                .environment(vault)
                .tint(.highlight)
        }
        .onChange(of: scenePhase) { _, phase in
            switch phase {
            case .background:
                vault.didLeave()
                Self.scheduleRefresh()
            case .active:
                vault.didReturn()
            default:
                break
            }
        }
        // Now and then, while the app sleeps: receive what the Mac sent and
        // send what waits here. Nothing is decrypted.
        .backgroundTask(.appRefresh(Self.refresh)) {
            Self.scheduleRefresh()
            await vault.synchronizeInBackground()
        }
    }

    /// Asks iOS for the next refresh, in an hour at the earliest: iOS picks
    /// the moment, from how the app is used.
    nonisolated static func scheduleRefresh() {
        let request = BGAppRefreshTaskRequest(identifier: refresh)
        request.earliestBeginDate = .now.addingTimeInterval(3600)
        try? BGTaskScheduler.shared.submit(request)
    }
}
