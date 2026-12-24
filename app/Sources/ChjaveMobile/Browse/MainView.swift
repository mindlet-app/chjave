import SwiftUI

/// The open vault: every entry, the folders, the settings. The banner of the
/// last copy sits above the tab bar, on every tab.
struct MainView: View {
    @Environment(VaultModel.self) private var vault

    var body: some View {
        TabView {
            Tab("All", image: "Icons/menu") {
                NavigationStack {
                    EntryListView()
                }
            }
            Tab("Folders", image: "Icons/folder") {
                NavigationStack {
                    FoldersView()
                }
            }
            Tab("Settings", image: "Icons/sliders") {
                NavigationStack {
                    SettingsView()
                }
            }
        }
        .tabViewBottomAccessory(isEnabled: vault.notice != nil) {
            if let notice = vault.notice {
                CopyBanner(notice: notice)
            }
        }
    }
}
