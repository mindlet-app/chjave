import ChjaveAssistant
import ChjaveCore
import Foundation
import Observation

/// The entry being created in the "new entry" sheet.
@MainActor
@Observable
final class NewEntryModel {
    /// Where the entry goes, folder included: "mindlet/notion".
    var path: String
    var username = ""
    var url = ""
    /// The `otpauth://` address the site gives, if any.
    var otpUri = ""
    /// Free text: recovery codes, a security question, why the account exists.
    var notes = ""

    let generator = GeneratorModel()
    /// The folders that already exist, offered as one-click choices.
    let folders: [String]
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

    /// The fields of the sheet, in the order `⇥` walks them. The password
    /// comes last: it is already filled, and typing in it replaces it.
    enum Input: CaseIterable, Hashable {
        case describe, path, username, url, otp, notes, password
    }

    /// The fields the sheet shows: the description only with an assistant.
    var inputs: [Input] { canDescribe ? Input.allCases : Input.allCases.filter { $0 != .describe } }

    /// Where the keyboard is. The view follows it, in both directions.
    var focus: Input?

    /// Moves the keyboard to the next field (+1) or the previous one (-1).
    func moveFocus(by offset: Int) {
        let all = inputs
        let current = focus.flatMap { all.firstIndex(of: $0) } ?? -1
        focus = all[(current + offset + all.count) % all.count]
    }

    init(folders: [String], folder: String, canDescribe: Bool = false) {
        self.folders = folders
        self.canDescribe = canDescribe
        path = folder.isEmpty ? "" : folder + "/"
        focus = canDescribe ? .describe : .path
    }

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

    /// Moves the entry to `folder`, keeping the name already typed.
    func place(in folder: String) {
        let name = trimmedPath.split(separator: "/", omittingEmptySubsequences: false).last.map(String.init) ?? ""
        path = folder + "/" + name
    }

    var otpIsInvalid: Bool {
        guard let uri = otpUri.nonBlank else { return false }
        return (try? otpCode(uri: uri, unixSeconds: 0)) == nil
    }

    var canCreate: Bool {
        let name = trimmedPath.split(separator: "/", omittingEmptySubsequences: false).last ?? ""
        return !name.isEmpty && !generator.password.isEmpty && !otpIsInvalid
    }

    var secret: SecretData {
        SecretData(
            password: generator.password, username: username.nonBlank, url: url.nonBlank, otpUri: otpUri.nonBlank,
            notes: notes)
    }
}

/// The password generator: a recipe, and the password it gives.
///
/// The password is made by the core, from the system's secure random
/// source; so is the count of its bits. Typing over it is allowed: the
/// account may already exist. The figure is then only an estimate.
@MainActor
@Observable
final class GeneratorModel {
    enum Kind: Hashable {
        case random, pin
    }

    var kind = Kind.random {
        didSet {
            if kind != oldValue { regenerate() }
        }
    }
    var digits = true {
        didSet {
            if digits != oldValue { regenerate() }
        }
    }
    var symbols = true {
        didSet {
            if symbols != oldValue { regenerate() }
        }
    }
    var avoidLookalikes = false {
        didSet {
            if avoidLookalikes != oldValue { regenerate() }
        }
    }

    private(set) var password = ""
    private(set) var entropyBits = 0.0
    private(set) var strength = Strength.weak
    /// False once the person typed their own password over ours.
    private(set) var isGenerated = true

    private var randomLength = 20
    private var pinLength = 6

    init() {
        regenerate()
    }

    var length: Int {
        get { kind == .random ? randomLength : pinLength }
        set {
            let clamped = min(max(newValue, lengthRange.lowerBound), lengthRange.upperBound)
            guard clamped != length else { return }
            if kind == .random { randomLength = clamped } else { pinLength = clamped }
            regenerate()
        }
    }

    var lengthRange: ClosedRange<Int> { kind == .random ? 8...64 : 4...12 }

    func changeLength(by offset: Int) {
        length += offset
    }

    /// Draws another password with the same recipe.
    func regenerate() {
        let recipe: PasswordRecipe =
            switch kind {
            case .random:
                .random(
                    length: UInt32(randomLength), digits: digits, symbols: symbols, avoidLookalikes: avoidLookalikes)
            case .pin: .pin(length: UInt32(pinLength))
            }
        let generated = generatePassword(recipe: recipe)
        password = generated.password
        entropyBits = generated.entropyBits
        strength = generated.strength
        isGenerated = true
    }

    /// The person typed in the field.
    func type(_ text: String) {
        guard text != password else { return }
        password = text
        let estimate = estimateStrength(password: text)
        entropyBits = estimate.entropyBits
        strength = estimate.strength
        isGenerated = false
    }
}
