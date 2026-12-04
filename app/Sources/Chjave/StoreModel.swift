import ChjaveCore
import Foundation
import Observation

/// What the panel shows. It asks the Rust core, then keeps the answer.
///
/// `@Observable` lets SwiftUI redraw a view when a property it reads changes.
/// `@MainActor` means every property is only touched from the main thread,
/// the one that draws.
@MainActor
@Observable
final class StoreModel {
    /// Every entry of the store, sorted by path.
    private(set) var entries: [Entry] = []
    /// The entries that match `query`, best first. This is the list on screen.
    private(set) var hits: [SearchHit] = []
    /// The line of `hits` that is selected.
    private(set) var selection = 0
    /// Why the store could not be read, in the core's own words.
    private(set) var failure: String?
    /// False until the store was read once, so nothing flashes at launch.
    private(set) var isLoaded = false

    /// What the person typed in the search field.
    var query = "" {
        didSet {
            if query != oldValue { search() }
        }
    }

    /// The standard location of a `pass` store.
    let storeURL = FileManager.default.homeDirectoryForCurrentUser.appending(path: ".password-store")

    func reload() async {
        do {
            entries = try await Self.readEntries(at: storeURL)
            failure = nil
        } catch {
            entries = []
            failure = error.localizedDescription
        }
        isLoaded = true
        search()
    }

    /// Moves the selection up (-1) or down (+1), stopping at both ends.
    func moveSelection(by offset: Int) {
        select(selection + offset)
    }

    func select(_ index: Int) {
        selection = min(max(index, 0), max(hits.count - 1, 0))
    }

    /// Asks the core which entries match. This runs on every keystroke, on
    /// the main thread: for a store of a few thousand entries it takes well
    /// under a millisecond, and staying synchronous keeps the list exactly in
    /// step with the field.
    private func search() {
        hits = searchEntries(entries: entries, query: query)
        selection = 0
    }

    /// Reads the store. `@concurrent` runs it off the main thread, so a slow
    /// disk never freezes the panel.
    @concurrent
    private nonisolated static func readEntries(at url: URL) async throws -> [Entry] {
        try listEntries(storePath: url.path(percentEncoded: false))
    }
}
