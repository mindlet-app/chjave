import SwiftUI

/// The first launch, the lock, or the vault. A cover hides everything while
/// the app is not in front: the app switcher shows no entry.
struct RootView: View {
    @Environment(VaultModel.self) private var vault
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        ZStack {
            switch vault.stage {
            case .setup:
                SetupView(vault: vault)
            case .locked:
                LockedView()
            case .open:
                MainView()
            }
            if scenePhase != .active {
                PrivacyCover()
            }
        }
        .animation(.default, value: vault.stage)
    }
}
