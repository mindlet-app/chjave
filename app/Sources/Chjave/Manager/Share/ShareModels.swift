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
    /// Where `↑↓` went last. The line may be gone since: see `selectedLine`.
    private var cursor: FolderLine?

    private let vault: VaultModel

    init(folder: String, vault: VaultModel) {
        self.folder = folder
        self.vault = vault
        overview = FolderOverviewModel(folder: folder, vault: vault)
    }

    /// Reads what the folder holds, then asks GnuPG about each of its keys.
    func load() async {
        await overview.load()
        isLoading = true
        defer { isLoading = false }
        do {
            sharing = try await vault.sharing(of: folder)
            failure = nil
        } catch {
            failure = Failure(error)
        }
    }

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
            _ = try await vault.removePerson(person.recipient, from: folder, toChange: paths)
            return true
        } catch {
            failure = Failure(error)
            return false
        }
    }
}
