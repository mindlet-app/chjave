import ChjaveCore
import ChjaveKit
import Observation

/// What the search panel holds while it is open: the query, the matching
/// entries, the selected line.
@MainActor
@Observable
final class PanelModel {
    /// What the person typed in the search field.
    var query = "" {
        didSet {
            guard query != oldValue else { return }
            failure = nil
            search()
        }
    }

    /// The entries to search in, the favorites then the most used. Set from
    /// the vault.
    var entries: [Entry] = [] {
        didSet {
            if entries != oldValue { search() }
        }
    }

    /// The entries that match `query`, best first. This is the list on screen.
    private(set) var hits: [SearchHit] = []
    /// The line of `hits` that is selected.
    private(set) var selection = 0

    /// An error to show in place of the list, until the next key press.
    var failure: Failure?
    /// A click on the star of a line.
    @ObservationIgnored var onToggleFavorite: (Entry) -> Void = { _ in }
    /// True while an entry is being decrypted.
    var isWorking = false

    var selectedEntry: Entry? {
        hits.indices.contains(selection) ? hits[selection].entry : nil
    }

    /// Moves the selection up (-1) or down (+1), stopping at both ends.
    func moveSelection(by offset: Int) {
        select(selection + offset)
    }

    func select(_ index: Int) {
        selection = min(max(index, 0), max(hits.count - 1, 0))
    }

    /// Takes the list again and stays on the same entry, wherever its line
    /// went: a pin moves it.
    func follow(_ path: String, in entries: [Entry]) {
        self.entries = entries
        select(hits.firstIndex { $0.entry.path == path } ?? selection)
    }

    /// Empties the field for the next time the panel opens.
    func reset() {
        query = ""
        failure = nil
        isWorking = false
        selection = 0
    }

    /// Asks the core which entries match. This runs on every keystroke, on
    /// the main thread: for a store of a few thousand entries it takes well
    /// under a millisecond, and staying synchronous keeps the list exactly in
    /// step with the field.
    private func search() {
        // Nothing typed yet: the favorites, each at its place. Then the core
        // ranks: a favorite only wins against an entry that matches as well.
        hits = searchEntries(entries: query.isEmpty ? entries.favoritesFirst : entries, query: query)
        selection = 0
    }
}
