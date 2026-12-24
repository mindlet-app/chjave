/// Where a link of the lists leads. Two types, so that a folder and an
/// entry of the same name never take each other's place.
struct EntryRoute: Hashable {
    let path: String
}

struct FolderRoute: Hashable {
    let name: String
}

/// The versions of an entry.
struct HistoryRoute: Hashable {
    let path: String
}
