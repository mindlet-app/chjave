import ChjaveCore
import ChjaveKit
import Foundation

/// One line of the list column: a title, or an entry.
enum ListRow: Identifiable, Equatable {
    /// The pinned entries, on top of the whole store.
    case favorites(count: Int)
    case group(folder: String, count: Int)
    case entry(Entry)

    var id: String {
        switch self {
        case .favorites: "favorites"
        case .group(let folder, _): "group:" + folder
        case .entry(let entry): entry.path
        }
    }

    var entry: Entry? {
        if case .entry(let entry) = self { entry } else { nil }
    }

    // MARK: The orders a list can have

    /// One block per folder under `top`, in alphabetical order; what sits
    /// right in `top` comes first, without a title. The `pinned` entries come
    /// before all, once.
    static func byFolder(_ entries: [Entry], under top: String, pinned: [Entry]) -> [ListRow] {
        let band: [ListRow] = pinned.isEmpty ? [] : [.favorites(count: pinned.count)] + pinned.map(Self.entry)
        let blocks = Dictionary(grouping: pinned.isEmpty ? entries : entries.filter { !$0.isFavorite }, by: \.folder)
        return band
            + FolderTree.sorted(blocks.keys).flatMap { folder -> [ListRow] in
                let lines = byName(blocks[folder] ?? [])
                // Under the favorites, the root of the store needs a title too.
                if folder == top, pinned.isEmpty { return lines.map(Self.entry) }
                // Inside "mindlet", "mindlet/prod" is called "prod".
                let name = top.isEmpty ? folder : String(folder.dropFirst(top.count + 1))
                return [.group(folder: name.isEmpty ? "/" : name, count: lines.count)] + lines.map(Self.entry)
            }
    }

    /// What needs renewing first, the soonest on top; then by name.
    static func byExpiry(_ entries: [Entry]) -> [ListRow] {
        byName(entries).enumerated()
            .map { (rank: $0.offset, daysLeft: $0.element.expiry?.daysLeft ?? .max, entry: $0.element) }
            .sorted { ($0.daysLeft, $0.rank) < ($1.daysLeft, $1.rank) }
            .map { .entry($0.entry) }
    }

    private static func byName(_ entries: [Entry]) -> [Entry] {
        entries.sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
    }
}
