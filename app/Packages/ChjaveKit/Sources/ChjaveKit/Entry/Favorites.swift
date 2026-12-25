import ChjaveCore

/// The entries pinned by the person: the ones of every day, before all the
/// others. Kept on this device beside what Chjave knows of the use, never in
/// the store, which may be shared.
extension [Entry] {
    /// The favorites by name, not by use: each one stays where the hand
    /// learnt to find it.
    public var favorites: [Entry] {
        filter(\.isFavorite).sorted { a, b in
            let byName = a.name.localizedStandardCompare(b.name)
            return byName != .orderedSame ? byName == .orderedAscending : a.path < b.path
        }
    }

    /// Those used at least once, the last one first.
    public var lastUsed: [Entry] {
        filter { $0.lastUsed != nil }.sorted { ($0.lastUsed ?? 0) > ($1.lastUsed ?? 0) }
    }

    /// The favorites, then the others in the order given.
    public var favoritesFirst: [Entry] { favorites + filter { !$0.isFavorite } }
}
