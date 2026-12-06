import ChjaveAssistant
import ChjaveCore
import CoreGraphics
import Foundation
import Observation

/// The entry being created in the "new entry" sheet.
@MainActor
@Observable
final class NewEntryModel {
    /// An account on a site, or a secret for developers: an API key, a
    /// token. They differ by their fields, not by how they are stored.
    enum Kind: Hashable {
        case account, dev
    }

    var kind: Kind {
        didSet {
            // The keyboard leaves a field that is no longer shown.
            if let focus, !inputs.contains(focus) { self.focus = .path }
        }
    }

    /// Where the entry goes, folder included: "mindlet/notion".
    var path: String
    var username = ""
    var url = ""
    /// What the site gives for two-factor codes, if anything: the
    /// `otpauth://` address, or the secret alone.
    var otpUri = "" {
        didSet { qrProblem = nil }
    }
    /// Why the last QR code gave nothing.
    var qrProblem: LocalizedStringResource?
    /// Free text: recovery codes, a security question, why the account exists.
    var notes = ""
    /// The variable programs read a secret for developers from.
    var env = ""
    /// The day it stops working: "2027-03-01". Optional.
    var expires = ""

    /// The password, or the value of a secret for developers. Empty at
    /// first: an account that already exists is pasted, `⌘G` makes one.
    let password = PasswordDraft()
    /// The folders that already exist, offered as the name is typed.
    let folders: [String]
    /// The folders that hold secrets for developers: offered first for one.
    let devFolders: [String]
    /// Where the last entry was created, in this window: offered first when
    /// the name is empty, to create several in a row.
    let recentFolder: String?
    /// Who will be able to read the entry, given its folder.
    var readers: [KeyInfo] = []
    var failure: Failure?
    var isSaving = false

    // MARK: The assistant

    /// True when the assistant can be asked: a key is saved.
    let canDescribe: Bool
    /// The account, in the person's words: "le compte Qonto de Mindlet".
    var description = ""
    private(set) var isSuggesting = false
    /// What the assistant filled in, kept to say why and what to check.
    private(set) var suggestion: FilingSuggestion?
    private(set) var suggestionFailure: Failure?

    /// The fields of the sheet, in the order `⇥` walks them: the order of
    /// the form of an entry being edited.
    enum Input: CaseIterable, Hashable {
        case describe, path, env, expires, username, url, password, otp, notes
    }

    /// The fields the sheet shows: the description only with an assistant,
    /// and the fields of the kind of entry.
    var inputs: [Input] {
        let hidden: Set<Input> = kind == .dev ? [.username, .url, .otp] : [.env, .expires]
        return Input.allCases.filter { !hidden.contains($0) && ($0 != .describe || canDescribe) }
    }

    /// Where the keyboard is. The view follows it, in both directions.
    var focus: Input?

    /// Moves the keyboard to the next field (+1) or the previous one (-1).
    func moveFocus(by offset: Int) {
        let all = inputs
        let current = focus.flatMap { all.firstIndex(of: $0) } ?? -1
        focus = all[(current + offset + all.count) % all.count]
    }

    /// `folder` is the folder being looked at: the entry starts there.
    /// Elsewhere the name starts empty, and the folders are offered.
    init(
        folders: [String], folder: String, devFolders: [String] = [], recentFolder: String? = nil,
        canDescribe: Bool = false, kind: Kind = .account
    ) {
        self.folders = folders
        self.devFolders = devFolders
        self.recentFolder = recentFolder.flatMap(\.nonBlank)
        self.canDescribe = canDescribe
        self.kind = kind
        path = folder.isEmpty ? "" : folder + "/"
        focus = canDescribe ? .describe : .path
    }

    /// An account, or a secret for developers: `⌃⇥` goes from one to the other.
    func toggleKind() {
        kind = kind == .account ? .dev : .account
    }

    // MARK: Completing the folder

    /// The folders that fit what is typed in the name, the best first: `⇥`
    /// takes it. "mi" gives "mindlet", "dev" gives "mindlet/dev". With an
    /// empty name, the folder of the last entry created, and for a secret
    /// for developers the folders that hold some.
    var completions: [String] {
        let typed = trimmedPath
        guard !typed.isEmpty else {
            let recent = recentFolder.map { [$0] } ?? []
            // For a secret, the folders of secrets come first.
            let offered = kind == .dev ? recent.filter(devFolders.contains) + devFolders + recent : recent
            return Array(unique(offered).prefix(3))
        }
        let lower = typed.lowercased()
        // The folder and its slash start with what is typed, and go further.
        let starting = folders.filter {
            let whole = ($0 + "/").lowercased()
            return whole.hasPrefix(lower) && whole.count > lower.count
        }
        // Without a slash yet, a folder deeper down counts too: "dev".
        let deeper =
            typed.contains("/")
            ? []
            : folders.filter { folder in
                !starting.contains(folder)
                    && folder.lowercased().split(separator: "/").dropFirst().contains { $0.hasPrefix(lower) }
            }
        return Array((ranked(starting) + ranked(deeper)).prefix(4))
    }

    /// The folders of secrets for developers first when one is created,
    /// then the shallow ones before those inside them.
    private func ranked(_ found: [String]) -> [String] {
        found.sorted { a, b in
            if kind == .dev, devFolders.contains(a) != devFolders.contains(b) { return devFolders.contains(a) }
            let (depthA, depthB) = (a.split(separator: "/").count, b.split(separator: "/").count)
            return depthA != depthB ? depthA < depthB : a.localizedStandardCompare(b) == .orderedAscending
        }
    }

    private func unique(_ folders: [String]) -> [String] {
        var seen = Set<String>()
        return folders.filter { seen.insert($0).inserted }
    }

    /// Counts the completions, so the view puts the caret after each one.
    private(set) var completionCount = 0

    /// Puts the entry in `folder`: the name is typed after it.
    func complete(with folder: String) {
        path = folder + "/"
        completionCount += 1
    }

    /// True when what is typed goes in a folder that does not exist yet:
    /// it will be created with the entry.
    var isNewFolder: Bool { !folder.isEmpty && !folders.contains(folder) }

    var canSuggest: Bool { canDescribe && !isSuggesting && description.nonBlank != nil }

    func startSuggesting() {
        isSuggesting = true
        suggestionFailure = nil
    }

    func failSuggesting(_ failure: Failure) {
        isSuggesting = false
        suggestionFailure = failure
    }

    /// Fills the sheet with what the assistant suggests. The name always
    /// takes the suggestion; a field already typed in is left alone.
    func apply(_ suggestion: FilingSuggestion) {
        isSuggesting = false
        self.suggestion = suggestion
        path = suggestion.path
        // A variable means a secret for developers.
        if let env = suggestion.env.nonBlank {
            kind = .dev
            if self.env.nonBlank == nil { self.env = env }
        }
        if username.nonBlank == nil { username = suggestion.username }
        if url.nonBlank == nil { url = suggestion.url }
        if notes.nonBlank == nil { notes = suggestion.notes }
        focus = .path
    }

    var trimmedPath: String { path.trimmingCharacters(in: .whitespaces) }

    /// The folder part of what was typed: "mindlet" for "mindlet/notion".
    var folder: String {
        guard let slash = trimmedPath.lastIndex(of: "/") else { return "" }
        return String(trimmedPath[..<slash])
    }

    /// The address the codes come from: as pasted, or built from the
    /// secret alone, named after the entry.
    var otpAddress: String? { TwoFactor.address(otpUri, entryPath: trimmedPath) }

    var otpIsInvalid: Bool { otpUri.nonBlank != nil && otpAddress == nil }

    /// Fills the code from a picture of its QR code.
    func readQr(_ image: CGImage?) async {
        guard let image else { return qrProblem = .otpQrNoImage }
        switch await TwoFactor.read(image) {
        case .address(let address): otpUri = address
        case .problem(let problem): qrProblem = problem
        }
    }

    var envIsInvalid: Bool { env.nonBlank.map { !isVariableName(name: $0) } ?? false }

    var expiresIsInvalid: Bool { expires.nonBlank.map { !isDay(text: $0) } ?? false }

    /// The variable the entry will have: the one typed, else the one the
    /// name suggests ("STRIPE_TEST" for "mindlet/dev/stripe-test").
    var variable: String { env.nonBlank ?? variableFor(path: trimmedPath) }

    var canCreate: Bool {
        let name = trimmedPath.split(separator: "/", omittingEmptySubsequences: false).last ?? ""
        let fieldsAreValid = kind == .dev ? !envIsInvalid && !expiresIsInvalid : !otpIsInvalid
        return !name.isEmpty && !password.text.isEmpty && fieldsAreValid
    }

    /// What will be encrypted: only the fields of the kind chosen.
    var secret: SecretData {
        switch kind {
        case .account:
            SecretData(
                password: password.text, username: username.nonBlank, url: url.nonBlank,
                otpUri: otpAddress, env: nil, expires: nil, notes: notes)
        case .dev:
            SecretData(
                password: password.text, username: nil, url: nil, otpUri: nil, env: variable,
                expires: expires.nonBlank, notes: notes)
        }
    }
}
