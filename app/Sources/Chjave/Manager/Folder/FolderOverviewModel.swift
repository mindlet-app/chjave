import ChjaveCore
import Foundation
import Observation

/// A line of a folder the keyboard can reach: what it holds, then its people.
enum FolderLine: Hashable {
    /// An entry, by its path.
    case entry(String)
    /// A subfolder in one line, by its path.
    case place(String)
    /// The last change.
    case change
    /// A person, by their rank in the list.
    case person(Int)
}

/// What a folder holds, at a glance: its secrets for developers, its
/// accounts and their websites, its last change. Nothing is decrypted: it is
/// what the names, the history and the last time each entry was opened say.
@MainActor
@Observable
final class FolderOverviewModel {
    /// The accounts of a subfolder, one by one. "" for the folder itself.
    struct Group: Identifiable {
        let name: String
        let accounts: [Entry]
        var id: String { name }
    }

    let folder: String
    private(set) var isLoaded = false

    /// The secrets for developers shown, the first to expire on top, and how
    /// many there are.
    private(set) var keys: [Entry] = []
    private(set) var keyCount = 0
    /// The accounts shown one by one, and how many there are in all.
    private(set) var groups: [Group] = []
    private(set) var accountCount = 0
    private(set) var otpCount = 0
    /// In a large folder, the subfolders instead of their accounts.
    private(set) var places: [Place] = []
    /// How many entries were never opened here, or not since Chjave notes
    /// their website.
    private(set) var unknownCount = 0
    private(set) var lastChange: JournalModel.Line?
    /// The entry the last change was about, when it is still there.
    private(set) var changedEntry: String?

    /// How many secrets are shown: the list has them all.
    private static let keyLimit = 6
    /// Past this many accounts, one line per subfolder says more.
    private static let accountLimit = 12

    private let vault: VaultModel

    init(folder: String, vault: VaultModel) {
        self.folder = folder
        self.vault = vault
    }

    func load() async {
        // A store that cannot be read already says so elsewhere.
        guard let overview = try? await vault.overview(of: folder) else { return }
        let author = await vault.author()

        let accounts = overview.places.flatMap(\.accounts)
        keys = Array(overview.keys.prefix(Self.keyLimit))
        keyCount = overview.keys.count
        accountCount = accounts.count
        otpCount = accounts.count { $0.hasOtp == true }
        unknownCount = (accounts + overview.keys).count { $0.hasOtp == nil || (!$0.isDevSecret && $0.site == nil) }

        let subfolders = overview.places.filter { !$0.name.isEmpty }
        if accounts.count > Self.accountLimit, subfolders.count > 1 {
            places = subfolders
            groups = Self.groups(overview.places.filter { $0.name.isEmpty })
        } else {
            places = []
            groups = Self.groups(overview.places)
        }

        lastChange = overview.lastChange.map { commit in
            JournalModel.Line(
                commit: commit, change: inside(describeChange(commit: commit)),
                isMine: commit.author == author, isPending: false)
        }
        changedEntry = overview.lastChange
            .map { describeChange(commit: $0).path }
            .flatMap { path in
                (folder.isEmpty || path.hasPrefix(folder + "/")) && vault.entries.contains { $0.path == path } ? path : nil
            }
        isLoaded = true
    }

    /// Every line the keys reach, from top to bottom.
    var lines: [FolderLine] {
        keys.map { .entry($0.path) } + groups.flatMap(\.accounts).map { .entry($0.path) } + places.map { .place($0.folder) }
            + (changedEntry == nil ? [] : [.change])
    }

    var hiddenKeyCount: Int { keyCount - keys.count }
    /// The accounts neither shown nor counted by the line of a subfolder.
    var hiddenAccountCount: Int {
        accountCount - groups.map(\.accounts.count).reduce(0, +) - places.map(\.accounts.count).reduce(0, +)
    }

    func entry(_ path: String) -> Entry? {
        (keys + groups.flatMap(\.accounts)).first { $0.path == path }
    }

    /// "prod/stripe" for "clients/indigo/prod/stripe".
    func name(of path: String) -> String {
        path.hasPrefix(folder + "/") ? String(path.dropFirst(folder.count + 1)) : path
    }

    /// The same, under the title of its subfolder: "stripe".
    func name(of path: String, under group: Group) -> String {
        let name = name(of: path)
        return group.name.isEmpty ? name : String(name.dropFirst(group.name.count + 1))
    }

    /// The groups that have accounts, up to the limit in all.
    private static func groups(_ places: [Place]) -> [Group] {
        var room = accountLimit
        return places.compactMap { place in
            let accounts = Array(place.accounts.prefix(room))
            room -= accounts.count
            return accounts.isEmpty ? nil : Group(name: place.name, accounts: accounts)
        }
    }

    /// The change, told from inside the folder.
    private func inside(_ change: Change) -> Change {
        var change = change
        change.path = name(of: change.path)
        change.previous = name(of: change.previous)
        return change
    }
}

extension Entry {
    /// The website to show and open. Nil when it has none, or is not known.
    var website: String? { site?.nonBlank }
}
