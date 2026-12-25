import ChjaveCore
import Foundation
import Observation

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
}

/// What Chjave learnt about an entry by decrypting it, kept while the window
/// is unlocked: enough to label a line and compute a code, never the
/// password. Forgotten as soon as Chjave locks.
struct EntryFacts: Equatable {
    var username: String?
    /// The `otpauth://` address two-factor codes are computed from.
    var otpUri: String?
}

/// What the main window holds: which screen it is on, which part of the
/// store the list shows, the selected entry, the form or sheet in front.
///
/// Views read it and call its actions; they hold no state of their own
/// beyond where the keyboard is.
@MainActor
@Observable
final class ManagerModel {
    /// The four faces of the window.
    enum Screen {
        /// Nothing is known yet: the store and the keys are being looked at.
        case loading
        /// First launch: no store, no usable key, or never set up.
        case setup
        case locked
        case main
    }

    /// The part of the store the list shows, chosen in the sidebar.
    enum Section: Hashable {
        case all
        /// Only the entries that have a two-factor code, with their codes.
        case otp
        /// The secrets for developers: those that expire first on top.
        case dev
        case recents
        /// "" is what belongs to no space, when there are some.
        case folder(String)
        /// The sync state and its journal, in place of list and detail.
        case sync
        /// The health of the store, in place of list and detail.
        case health
        /// Entries a point of the health named: "3 entries share a password".
        case found(Found)
    }

    /// A list the health screen asked for.
    struct Found: Hashable {
        let title: String
        let paths: [String]
    }

    /// A decision that blocks the window until it is taken.
    enum Sheet {
        case new(NewEntryModel)
        case delete(Entry)
        case restore(HistoryModel)
        case conflict(ConflictModel)
        case imported(ImportDone)
        case addPerson(AddPersonModel)
        case removePerson(RemovePersonModel)
        case moveFolder(MoveFolderModel)
        case tidy(TidyModel)
        case addSpace(AddSpaceModel)
        case invite(InviteModel)
        case leaveSpace(LeaveSpaceModel)
        case file(FileSheet)
    }

    let services: Services
    let detail: DetailModel
    let files: FilesModel
    let journal: JournalModel
    let setup: SetupModel
    let health: HealthModel
    /// Opens the settings on one section: the key backup lives there.
    var openSettings: (SettingsWindowModel.Section) -> Void = { _ in }

    /// The folder of the last entry created in this window: offered first
    /// for the next one.
    var lastCreatedFolder: String?

    var section: Section = .all {
        didSet {
            if section != oldValue { sectionChanged() }
        }
    }

    /// The folders unfolded in the sidebar, kept between launches.
    private(set) var openFolders: Set<String> {
        didSet { services.settings.defaults.set(openFolders.sorted(), forKey: Self.openFoldersKey) }
    }
    private static let openFoldersKey = "sidebar.openFolders"

    /// What was typed in the filter field.
    var filter = "" {
        didSet {
            if filter != oldValue { rebuild() }
        }
    }

    /// True while the keyboard is in the filter field. The view follows it,
    /// in both directions.
    var isFiltering = false

    /// The lines of the list column, for the current section and filter.
    private(set) var rows: [ListRow] = []
    /// The path of the selected entry.
    private(set) var selection: String?

    /// The form that replaces the detail while an entry is edited.
    var form: EntryFormModel?
    /// The versions of an entry, in place of the list and the detail.
    var history: HistoryModel?
    /// An export of another password manager, in place of the whole
    /// window until it is written or dropped.
    var importing: ImportModel?
    /// The folder of the sidebar, shown for itself in place of an entry:
    /// what it holds and who can decrypt it. Nil once an entry is selected.
    var folderDetail: FolderModel?
    /// The same, kept while one of its entries is looked at.
    var lastFolder: FolderModel?
    var sheet: Sheet?

    private(set) var facts: [String: EntryFacts] = [:]
    /// Why the codes of the two-factor view could not all be computed.
    private(set) var codesFailure: Failure?
    private(set) var isLoadingCodes = false
    private var codes: Task<Void, Never>?

    #if DEBUG
        /// Lets a script show a screen the sandbox cannot reach (locked).
        var forcedScreen: Screen?
    #endif

    init(services: Services) {
        self.services = services
        openFolders = Set(services.settings.defaults.stringArray(forKey: Self.openFoldersKey) ?? [])
        setup = SetupModel(services: services)
        journal = JournalModel(vault: services.vault)
        health = HealthModel(vault: services.vault, setup: setup) { [services] in
            await services.lock.ensureUnlocked()
        }
        files = FilesModel(vault: services.vault) { [services] in await services.lock.ensureUnlocked() }
        detail = DetailModel(vault: services.vault, settings: services.settings)
        // The detail decrypts through `read`, so what it learns is shared.
        detail.read = { [weak self] path in
            guard let self else { throw Locked() }
            return try await read(path)
        }
    }

    var vault: VaultModel { services.vault }

    /// True from the moment the window is asked for until Touch ID has been
    /// requested for that opening.
    /// The name of a new entry asked for while the window could not show
    /// its sheet yet. Nil when none is waiting.
    private var awaitedNewEntry: String?
    private var unlockIsWanted = false
    private var windowIsKey = false

    var screen: Screen {
        #if DEBUG
            if let forcedScreen { return forcedScreen }
        #endif
        guard let isNeeded = setup.isNeeded else { return .loading }
        if isNeeded { return .setup }
        return services.lock.isLocked ? .locked : .main
    }

    // MARK: Life of the window

    /// Called each time the window comes on screen.
    func appear() {
        services.lock.lockIfIdle()
        awaitedNewEntry = nil
        // Opening the window is asking to see: the system dialog comes by
        // itself, the locked screen stays behind it.
        unlockIsWanted = true
        Task {
            await setup.refresh()
            await vault.reload()
            if section == .sync { await journal.refresh() }
            unlockIfWanted()
        }
    }

    /// Opens the sheet for a new entry now, or as soon as the entries are
    /// on screen: at launch the store is still being read, and a locked
    /// window waits for the finger first.
    func newEntryWhenReady(named name: String) {
        if screen == .main { newEntry(named: name) } else { awaitedNewEntry = name }
    }

    /// The window got the keyboard, or lost it.
    func keyChanged(_ isKey: Bool) {
        windowIsKey = isKey
        if isKey { unlockIfWanted() } else { resignedKey() }
    }

    /// Asks for Touch ID once per opening, and only when the window is in
    /// front with the keyboard. Asked earlier, the dialog shows before
    /// Chjave is the active app, ends up behind the window that follows,
    /// and waits for a click instead of a finger.
    private func unlockIfWanted() {
        guard unlockIsWanted, windowIsKey, screen != .loading else { return }
        unlockIsWanted = false
        if screen == .locked { unlock() }
    }

    /// The vault read the store again: the list follows.
    func entriesChanged() {
        rebuild()
        health.markStale()
    }

    /// The window went from one face to another: locked, unlocked, set up.
    /// Nothing is decrypted while the entries are not on screen.
    func screenChanged() {
        switch screen {
        case .main:
            detail.show(selectedEntry)
            if section == .otp { loadCodes() }
            if let name = awaitedNewEntry {
                awaitedNewEntry = nil
                newEntry(named: name)
            }
        case .locked: forgetSecrets()
        case .loading, .setup: detail.show(nil)
        }
    }

    /// The window is no longer in front: nothing stays in clear behind it.
    func resignedKey() {
        detail.hide()
        history?.hide()
        if case .conflict(let conflict) = sheet { conflict.hide() }
        form?.isRevealed = false
    }

    /// Unlocks, from the locked screen. The system shows its own dialog.
    func unlock() {
        Task { _ = await services.lock.ensureUnlocked() }
    }

    private func forgetSecrets() {
        codes?.cancel()
        facts = [:]
        codesFailure = nil
        detail.show(nil)
        files.forget()
        form = nil
        history = nil
        importing = nil
        sheet = nil
        health.forget()
        if case .found = section { section = .health }
    }

    // MARK: The list

    var entryRows: [Entry] {
        rows.compactMap {
            if case .entry(let entry) = $0 { entry } else { nil }
        }
    }

    var selectedEntry: Entry? {
        entryRows.first { $0.path == selection }
    }

    /// True when the lines mix folders, so each one has to say its own.
    var rowsShowFolder: Bool {
        switch section {
        case .all, .folder: !filter.isEmpty
        case .otp, .dev, .recents, .found: true
        case .sync, .health: false
        }
    }

    func select(_ path: String?) {
        if path != nil { folderDetail = nil }
        guard path != selection else { return }
        selection = path
        form = nil
        detail.show(screen == .main ? selectedEntry : nil)
    }

    /// Moves the selection up (-1) or down (+1), stopping at both ends.
    func moveSelection(by offset: Int) {
        let entries = entryRows
        guard !entries.isEmpty else { return }
        let current = entries.firstIndex { $0.path == selection } ?? (offset > 0 ? -1 : entries.count)
        // Above the first entry of a folder: the folder itself.
        if case .folder = section, current == 0, offset < 0, filter.isEmpty {
            showFolder()
            return
        }
        select(entries[min(max(current + offset, 0), entries.count - 1)].path)
    }

    // MARK: The folders of the sidebar

    /// The folders in sight, each under the one that holds it.
    var folderLines: [FolderNode] { spaceBlocks.flatMap(\.lines) }

    func setFolder(_ folder: String, open: Bool) {
        if open {
            openFolders.insert(folder)
            return
        }
        openFolders.remove(folder)
        // What was looked at goes out of sight: its closed folder instead.
        if case .folder(let current) = section, current != folder, FolderTree.contains(folder, current) {
            section = .folder(folder)
        }
    }

    /// Unfolds what hides `folder`.
    private func revealFolder(_ folder: String) {
        let above = Set(FolderTree.lineage(of: folder).dropLast())
        if !above.isSubset(of: openFolders) { openFolders.formUnion(above) }
    }

    /// `→` unfolds the folder looked at, then goes to its first subfolder.
    func stepIntoFolder() {
        guard case .folder(let folder) = section else { return }
        // The title of a block: its folders are always in sight.
        if let block = spaceBlocks.first(where: { $0.folder == folder }) {
            if let first = block.lines.first { section = .folder(first.path) }
            return
        }
        let lines = folderLines
        guard let index = lines.firstIndex(where: { $0.path == folder }), lines[index].hasChildren else { return }
        if openFolders.contains(folder) { section = .folder(lines[index + 1].path) } else { setFolder(folder, open: true) }
    }

    /// `←` folds it, then goes to the folder above.
    func stepOutOfFolder() {
        guard case .folder(let folder) = section else { return }
        let hasChildren = folderLines.first { $0.path == folder }?.hasChildren == true
        if hasChildren, openFolders.contains(folder) {
            setFolder(folder, open: false)
        } else if !FolderTree.parent(of: folder).isEmpty {
            section = .folder(FolderTree.parent(of: folder))
        }
    }

    /// How many secrets expired or expire within 30 days: the reminder in
    /// the sidebar.
    var dueCount: Int {
        vault.entries.count { $0.expiry?.isDue == true }
    }

    private func sectionChanged() {
        filter = ""
        isFiltering = false
        form = nil
        history = nil
        folderDetail = nil
        lastFolder = nil
        if case .folder(let folder) = section {
            revealFolder(folder)
            showFolder()
        }
        rebuild()
        switch section {
        case .otp: loadCodes()
        case .sync: Task { await journal.refresh(fromTheTop: true) }
        // Opened for the first time: the analysis is what the screen is for.
        // Opened for the first time, or the entries changed since: the
        // analysis is what the screen is for.
        case .health: if health.audit == nil || health.isStale { Task { await health.analyze() } }
        default: break
        }
    }

    /// The folder the list goes through, block by block: "" for the whole
    /// store. Nil for the lists that are not about folders.
    private var sectionFolder: String? {
        switch section {
        case .all: ""
        case .folder(let folder): folder
        default: nil
        }
    }

    private func rebuild() {
        let entries = vault.entries
        // A folder that lost its last entry no longer exists. A space does.
        if case .folder(let folder) = section, !entries.contains(where: { isIn(folder, $0) }), vault.isLoaded,
            folder.isEmpty ? vault.sharedSpaces.isEmpty : !vault.sharedSpaces.contains(folder)
        {
            section = .all
            return
        }
        let scoped: [Entry] =
            switch section {
            case .all, .sync, .health: entries
            case .found(let found): found.paths.compactMap { path in entries.first { $0.path == path } }
            case .otp: entries.filter { $0.hasOtp == true }
            case .dev: entries.filter(\.isDevSecret)
            case .recents: Array(vault.entries.lastUsed.prefix(20))
            case .folder(let folder): entries.filter { isIn(folder, $0) }
            }
        let byName: (Entry, Entry) -> Bool = { $0.name.localizedStandardCompare($1.name) == .orderedAscending }

        if !filter.isEmpty {
            rows = searchEntries(entries: scoped, query: filter).map { .entry($0.entry) }
        } else if let top = sectionFolder {
            // One block per folder, in alphabetical order; what sits right
            // there comes first, without a title.
            // Of the whole store, the favorites come before, and only there.
            let pinned = section == .all ? scoped.favorites : []
            let band: [ListRow] = pinned.isEmpty ? [] : [.favorites(count: pinned.count)] + pinned.map { .entry($0) }
            let folders = Dictionary(grouping: pinned.isEmpty ? scoped : scoped.filter { !$0.isFavorite }, by: \.folder)
            rows = band + folders.keys.sorted { $0.localizedStandardCompare($1) == .orderedAscending }.flatMap { folder in
                let lines = (folders[folder] ?? []).sorted(by: byName)
                // Inside "mindlet", "mindlet/prod" is called "prod".
                let name = top.isEmpty ? folder : String(folder.dropFirst(top.count + 1))
                // Under the favorites, the root of the store needs a title too.
                let isBare = folder == top && pinned.isEmpty
                let title: [ListRow] = isBare ? [] : [.group(folder: name.isEmpty ? "/" : name, count: lines.count)]
                return title + lines.map { .entry($0) }
            }
        } else if section == .dev {
            // What needs renewing first, the soonest on top; then by name.
            rows = scoped.sorted { a, b in
                let (left, right) = (a.expiry.map(\.daysLeft) ?? .max, b.expiry.map(\.daysLeft) ?? .max)
                return left != right ? left < right : byName(a, b)
            }
            .map { .entry($0) }
        } else {
            rows = scoped.map { .entry($0) }
        }

        // The folder itself is on screen: no entry is selected.
        if folderDetail != nil, filter.isEmpty {
            if selection != nil { select(nil) }
            return
        }
        let paths = entryRows.map(\.path)
        if let selection, paths.contains(selection) { return }
        select(paths.first)
    }

    // MARK: Decrypting

    /// Thrown when Chjave stayed locked: there is nothing to say, the locked
    /// screen already says it.
    struct Locked: Error {}

    /// Decrypts an entry, after making sure Chjave is unlocked, and
    /// remembers what its line in the list can show.
    func read(_ path: String) async throws -> SecretData {
        guard await services.lock.ensureUnlocked() else { throw Locked() }
        let secret = try await vault.read(path)
        facts[path] = EntryFacts(username: secret.username?.nonBlank, otpUri: secret.otpUri?.nonBlank)
        // The core just learnt whether this entry has a two-factor code, a
        // variable, an expiry, a website: read the list again if its line said otherwise.
        let known = vault.entries.first { $0.path == path }
        let hasOtp = secret.otpUri?.nonBlank != nil
        if known?.hasOtp != hasOtp || known?.env != secret.env?.nonBlank || known?.expires != secret.expires?.nonBlank
            || known?.site == nil
        {
            await vault.reload()
        }
        return secret
    }

    /// The two-factor code of an entry at `date`, once its setup is known.
    func code(for path: String, at date: Date) -> OtpCode? {
        guard let uri = facts[path]?.otpUri else { return nil }
        return try? otpCode(uri: uri, unixSeconds: UInt64(max(date.timeIntervalSince1970, 0)))
    }

    /// Reads the two-factor setup of every entry that may have one.
    ///
    /// Whether an entry has a code is written inside its encrypted file. The
    /// core remembers the answer once an entry was decrypted on this Mac; the
    /// first visit here decrypts the ones it does not know yet.
    private func loadCodes() {
        codes?.cancel()
        codes = Task {
            codesFailure = nil
            let unknown = vault.entries.filter { $0.hasOtp != false && facts[$0.path] == nil }
            guard !unknown.isEmpty else { return }
            isLoadingCodes = true
            defer { isLoadingCodes = false }
            for entry in unknown {
                guard !Task.isCancelled, section == .otp else { return }
                do {
                    _ = try await read(entry.path)
                } catch is Locked {
                    return
                } catch {
                    codesFailure = Failure(error)
                    break
                }
            }
            // The core now knows which entries have a code: read the list again.
            await vault.reload()
        }
    }
}

extension String {
    /// Nil for a string that only holds spaces.
    var nonBlank: String? {
        let trimmed = trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? nil : trimmed
    }
}
