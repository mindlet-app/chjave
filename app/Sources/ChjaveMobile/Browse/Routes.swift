import SwiftUI

/// Where a link leads. One type for the whole stack: it can then be read
/// back, to leave a folder that no longer exists.
enum Route: Hashable {
    /// The full path: "clients/aurore". "" is the store without its spaces.
    case folder(String)
    case entry(String)
    /// The versions of an entry.
    case history(String)
    case version(VersionRoute)
}

extension View {
    /// The screen of each route: said once, at the root of a stack.
    func routed() -> some View {
        navigationDestination(for: Route.self) { route in
            switch route {
            case .folder(let folder): EntryListView(folder: folder)
            case .entry(let path): EntryDetailView(path: path)
            case .history(let path): HistoryView(path: path)
            case .version(let version): VersionView(route: version)
            }
        }
    }
}
