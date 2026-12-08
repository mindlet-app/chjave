import SwiftUI

/// Chjave on the iPhone: the same `pass` store as the Mac, read and synced
/// with OpenPGP and Git in this process.
@main
struct ChjaveMobileApp: App {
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
            case .background: vault.didLeave()
            case .active: vault.didReturn()
            default: break
            }
        }
    }
}
