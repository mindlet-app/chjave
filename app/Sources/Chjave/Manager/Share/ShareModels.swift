import AppKit
import ChjaveCore
import Observation

/// A folder, shown for itself in place of an entry: what it holds, then who
/// can decrypt it.
@MainActor
@Observable
final class FolderModel {
    let folder: String
    let overview: FolderOverviewModel
    private(set) var sharing: FolderSharing?
    private(set) var failure: Failure?
    private(set) var isLoading = false
    /// For a space: the keys it holds that ask for something.
    var keys: SpaceKeys? { vault.spaceKeys[folder] }
    /// For a space on GitHub: who can reach its repository.
    private(set) var members: [GitHubMember] = []
    private(set) var membersFailure: Failure?
    /// Where `↑↓` went last. The line may be gone since: see `selectedLine`.
    private var cursor: FolderLine?

    private let vault: VaultModel

    init(folder: String, vault: VaultModel) {
        self.folder = folder
        self.vault = vault
        overview = FolderOverviewModel(folder: folder, vault: vault)
    }

    /// Reads what the folder holds, asks GnuPG about each of its keys, and
    /// GitHub who reaches it.
    func load() async {
        await refresh()
        await loadMembers()
    }

    /// The same without the network, after a change in the store.
    func refresh() async {
        await overview.load()
        isLoading = true
        defer { isLoading = false }
        do {
            sharing = try await vault.sharing(of: folder)
            failure = nil
        } catch {
            failure = Failure(error)
        }
        // Someone invited may have come since.
        if members.contains(where: \.isPending) { await loadMembers() }
    }

    /// Asks GitHub who can reach the repository. Uses the network.
    func loadMembers() async {
        guard let repository else { return }
        do {
            members = try await vault.gitHubMembers(of: repository)
            membersFailure = nil
        } catch {
            membersFailure = Failure(error)
        }
    }

    /// The folder has its own repository.
    var isSpace: Bool { vault.sharedSpaces.contains(folder) }
    var status: SyncStatus? { vault.status(of: folder) }
    var badge: SyncBadge { vault.badge(of: folder) }
    /// "owner/name" for a space on GitHub.
    var repository: String? { isSpace ? status?.remoteUrl.flatMap { githubRepository(url: $0) } : nil }
    /// A folder of the store, in no space: it can become one.
    var canBecomeSpace: Bool { !folder.isEmpty && !isSpace && vault.space(of: folder).isEmpty }

    /// The lines of the overview, then the people.
    var lines: [FolderLine] { overview.lines + people.indices.map { .person($0) } }

    var selectedLine: FolderLine? {
        let lines = lines
        return cursor.flatMap { lines.contains($0) ? $0 : nil } ?? lines.first
    }

    var people: [Person] { sharing?.people ?? [] }
    var isShared: Bool { people.count > 1 }
    /// How many people GnuPG has no key for. Until it does, the folder can
    /// be read here, not written in.
    var missingKeys: Int { people.count { $0.key == nil } }
    /// False while the folder follows the list of a folder above it.
    var hasOwnList: Bool { sharing?.decidedBy == folder }
    var entryCount: Int { vault.entries(decidedBy: folder).count }
    /// Only someone who reads can take another away.
    func canRemove(_ person: Person) -> Bool { !person.isMine && isReadable }

    /// Letting someone in is encrypting the entries for them too: only who
    /// reads them can.
    var canAddPerson: Bool { !folder.isEmpty && isReadable }

    /// A key GnuPG does not know yet may have left its name in the space.
    func name(of person: Person) -> String {
        guard person.key == nil, let keys,
            let offer = (keys.toCheck + keys.requests).first(where: { $0.key.fingerprint == person.recipient })
        else { return person.name }
        return Formats.name(of: offer.key.userId)
    }

    /// Your key opened it, and someone took it off: nothing waits either.
    var isTakenOff: Bool { isSpace && !isReadable && keys.map { $0.yoursWaiting == nil } == true }

    /// Your key opens it. False just after joining.
    var isReadable: Bool { sharing == nil || people.contains(where: \.isMine) }

    var selectedPerson: Person? {
        if case .person(let index) = selectedLine { people[index] } else { nil }
    }

    func select(_ line: FolderLine) {
        cursor = line
    }

    /// Back from an entry: the cursor is on its line, or still on the last
    /// change that led to it.
    func comeBack(from path: String) {
        if selectedLine == .change, overview.changedEntry == path { return }
        cursor = .entry(path)
    }

    func moveSelection(by offset: Int) {
        let lines = lines
        guard let current = selectedLine.flatMap({ lines.firstIndex(of: $0) }) else { return }
        cursor = lines[min(max(current + offset, 0), lines.count - 1)]
    }
}

/// Adding someone to a folder, in three steps: their public key, its
/// fingerprint read aloud by them, then the folder encrypted again.
@MainActor
@Observable
final class AddPersonModel {
    enum Step { case key, fingerprint, working }

    let folder: String
    let people: [Person]
    let entryCount: Int
    private(set) var step: Step = .key
    /// Where the key came from: a file name, or the clipboard.
    private(set) var source = ""
    private(set) var key: KeyInfo?
    /// The person read the fingerprint aloud, and it matched.
    var hasRead = false
    private(set) var failure: Failure?
    private(set) var isReading = false

    private var data: Data?
    private let vault: VaultModel

    init(folder: String, people: [Person], entryCount: Int, vault: VaultModel) {
        self.folder = folder
        self.people = people
        self.entryCount = entryCount
        self.vault = vault
    }

    /// "Camille", from "Camille Rossi <camille@exemple.fr>".
    var firstName: String {
        let name = Formats.name(of: key?.userId ?? "")
        return name.split(separator: " ").first.map(String.init) ?? name
    }

    var name: String { Formats.name(of: key?.userId ?? "") }
    var email: String { Formats.email(of: key?.userId ?? "") ?? "" }

    /// Already one of the people of the folder.
    var isAlreadyThere: Bool {
        guard let key else { return false }
        return people.contains { $0.key?.fingerprint == key.fingerprint }
    }

    /// In the list of the folder already, but this Mac did not have the key:
    /// it is learned, and nothing is encrypted again.
    var isMissingKey: Bool {
        guard let key, !isAlreadyThere else { return false }
        return people.contains { person in
            person.key == nil && person.recipient.count >= 16
                && key.fingerprint.hasSuffix(person.recipient.uppercased().replacing(/^0X/, with: ""))
        }
    }

    /// The others who will receive the change: the people who are not you.
    var others: [String] { people.filter { !$0.isMine }.map(\.name) }

    var canConfirm: Bool { step == .fingerprint && key != nil && hasRead && !isAlreadyThere }

    func readFile(_ url: URL) {
        Task {
            do {
                let data = try Data(contentsOf: url)
                await read(data, source: url.lastPathComponent)
            } catch {
                failure = Failure(error)
            }
        }
    }

    func readClipboard() {
        guard let text = NSPasteboard.general.string(forType: .string), !text.isEmpty else {
            failure = Failure(VaultError.NoKeyFound)
            return
        }
        Task { await read(Data(text.utf8), source: String(localized: .shareAddFromClipboard)) }
    }

    /// A key found in the space, ready to be checked.
    func show(_ offer: KeyOffer) {
        data = offer.data
        source = String(localized: .spaceKeySource)
        key = offer.key
        hasRead = false
        failure = nil
        step = .fingerprint
    }

    private func read(_ data: Data, source: String) async {
        isReading = true
        defer { isReading = false }
        do {
            let keys = try await vault.readPublicKey(data)
            guard let first = keys.first else { throw VaultError.NoKeyFound }
            self.data = data
            self.source = source
            key = first
            hasRead = false
            failure = nil
            step = .fingerprint
        } catch {
            failure = Failure(error)
        }
    }

    func back() {
        guard step == .fingerprint else { return }
        step = .key
        key = nil
        data = nil
        hasRead = false
    }

    /// Adds the key and encrypts the folder again. Returns how many entries.
    func confirm() async -> Int? {
        guard canConfirm, let key, let data else { return nil }
        step = .working
        failure = nil
        do {
            return try await vault.addPerson(to: folder, key: data, fingerprint: key.fingerprint)
        } catch {
            failure = Failure(error)
            step = .fingerprint
            return nil
        }
    }
}

/// Taking someone off a folder: what they already read stays readable to
/// them, so the passwords they could see are listed, to change.
@MainActor
@Observable
final class RemovePersonModel {
    let folder: String
    let person: Person
    let entries: [Entry]
    /// The passwords to change, ticked by default.
    private(set) var checked: Set<String>
    /// The website of each entry, once decrypted.
    private(set) var websites: [String: String] = [:]
    private(set) var focus = 0
    private(set) var isWorking = false
    private(set) var failure: Failure?
    /// The GitHub accounts that reach the repository of the space, you
    /// aside: which one is this person, nobody but you can tell.
    private(set) var accounts: [String] = []
    /// Those to take off the repository too.
    private(set) var accountsToRemove: Set<String> = []
    private var repository: String?
    /// The key is off already: a second try only finishes the accounts.
    private var isRemoved = false

    private let vault: VaultModel
    private let read: (String) async throws -> SecretData

    init(folder: String, person: Person, entries: [Entry], vault: VaultModel, read: @escaping (String) async throws -> SecretData) {
        self.folder = folder
        self.person = person
        self.entries = entries
        self.vault = vault
        self.read = read
        checked = Set(entries.map(\.path))
    }

    var firstName: String {
        person.name.split(separator: " ").first.map(String.init) ?? person.name
    }

    /// Reads where each password is used. Never the password itself.
    func loadWebsites() async {
        for entry in entries {
            guard let secret = try? await read(entry.path) else { return }
            if let url = secret.url?.nonBlank { websites[entry.path] = Formats.host(url) }
        }
    }

    /// Asks GitHub who can reach the space. The only one there is chosen.
    func loadAccounts(of repository: String?) async {
        guard let repository else { return }
        self.repository = repository
        async let members = vault.gitHubMembers(of: repository)
        async let state = vault.gitHubState()
        guard let members = try? await members, let account = try? await state.account else { return }
        accounts = members.map(\.login).filter { $0 != account }
        if accounts.count == 1, vault.keyCount(of: folder) == 2 { accountsToRemove = Set(accounts) }
    }

    func toggleAccount(_ login: String) {
        if accountsToRemove.contains(login) { accountsToRemove.remove(login) } else { accountsToRemove.insert(login) }
    }

    func toggle(_ path: String) {
        if checked.contains(path) { checked.remove(path) } else { checked.insert(path) }
    }

    func toggleFocused() {
        guard entries.indices.contains(focus) else { return }
        toggle(entries[focus].path)
    }

    func moveFocus(by offset: Int) {
        guard !entries.isEmpty else { return }
        focus = min(max(focus + offset, 0), entries.count - 1)
    }

    func setFocus(_ index: Int) {
        if entries.indices.contains(index) { focus = index }
    }

    func confirm() async -> Bool {
        guard !isWorking else { return false }
        isWorking = true
        defer { isWorking = false }
        do {
            let paths = entries.map(\.path).filter { checked.contains($0) }
            if !isRemoved {
                _ = try await vault.removePerson(person.recipient, from: folder, toChange: paths)
                isRemoved = true
            }
            // Then the repository: they would still see the names.
            for login in accountsToRemove.sorted() {
                guard let repository else { break }
                try await vault.gitHubRemove(login, from: repository)
                accountsToRemove.remove(login)
            }
            return true
        } catch {
            failure = Failure(error)
            return false
        }
    }
}
