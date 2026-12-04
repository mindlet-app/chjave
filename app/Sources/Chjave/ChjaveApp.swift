import SwiftUI

/// Where the app starts. It owns the one `StoreModel` and hands it to the window.
@main
struct ChjaveApp: App {
    @State private var store = StoreModel()

    var body: some Scene {
        Window("Chjave", id: "main") {
            EntryListView(store: store)
        }
        .windowStyle(.hiddenTitleBar)
        .windowResizability(.contentSize)
    }
}
