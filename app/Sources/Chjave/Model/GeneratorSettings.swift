import ChjaveCore
import Foundation
import Observation

/// How passwords are generated: a recipe chosen once and kept. It is the
/// same in a new entry and in an entry being edited, and it survives a
/// relaunch: most people set it once and never touch it again.
///
/// The password itself is made by the core, from the system's secure
/// random source.
@MainActor
@Observable
final class GeneratorSettings {
    enum Kind: String {
        case random, pin
    }

    var kind: Kind { didSet { save() } }
    var digits: Bool { didSet { save() } }
    var symbols: Bool { didSet { save() } }
    var avoidLookalikes: Bool { didSet { save() } }
    private var randomLength: Int { didSet { save() } }
    private var pinLength: Int { didSet { save() } }

    /// True while the recipe is shown under the password. Closed at each
    /// launch: the recipe is out of the way once chosen.
    var isOpen = false

    private let defaults: UserDefaults

    private enum Key {
        static let kind = "generator.kind"
        static let digits = "generator.digits"
        static let symbols = "generator.symbols"
        static let avoidLookalikes = "generator.avoidLookalikes"
        static let randomLength = "generator.length"
        static let pinLength = "generator.pinLength"
    }

    init(defaults: UserDefaults) {
        self.defaults = defaults
        kind = defaults.string(forKey: Key.kind).flatMap(Kind.init) ?? .random
        digits = defaults.object(forKey: Key.digits) as? Bool ?? true
        symbols = defaults.object(forKey: Key.symbols) as? Bool ?? true
        avoidLookalikes = defaults.object(forKey: Key.avoidLookalikes) as? Bool ?? false
        let random = defaults.integer(forKey: Key.randomLength)
        randomLength = (8...64).contains(random) ? random : 20
        let pin = defaults.integer(forKey: Key.pinLength)
        pinLength = (4...12).contains(pin) ? pin : 6
    }

    var length: Int {
        get { kind == .random ? randomLength : pinLength }
        set {
            let clamped = min(max(newValue, lengthRange.lowerBound), lengthRange.upperBound)
            if kind == .random { randomLength = clamped } else { pinLength = clamped }
        }
    }

    var lengthRange: ClosedRange<Int> { kind == .random ? 8...64 : 4...12 }

    func changeLength(by offset: Int) {
        length += offset
    }

    var recipe: PasswordRecipe {
        switch kind {
        case .random:
            .random(length: UInt32(randomLength), digits: digits, symbols: symbols, avoidLookalikes: avoidLookalikes)
        case .pin: .pin(length: UInt32(pinLength))
        }
    }

    /// A new password, with the exact count of its bits.
    func make() -> GeneratedPassword {
        generatePassword(recipe: recipe)
    }

    /// The recipe in a few words, on the closed line: "20 caractères,
    /// chiffres, symboles", "code de 6 chiffres".
    var summary: String {
        guard kind == .random else { return String(localized: .generatorSummaryPin(length: pinLength)) }
        var parts = [String(localized: .generatorSummaryLength(length: randomLength))]
        if digits { parts.append(String(localized: .generatorSummaryDigits)) }
        if symbols { parts.append(String(localized: .generatorSummarySymbols)) }
        if avoidLookalikes { parts.append(String(localized: .generatorSummaryLookalikes)) }
        return parts.joined(separator: ", ")
    }

    private func save() {
        defaults.set(kind.rawValue, forKey: Key.kind)
        defaults.set(digits, forKey: Key.digits)
        defaults.set(symbols, forKey: Key.symbols)
        defaults.set(avoidLookalikes, forKey: Key.avoidLookalikes)
        defaults.set(randomLength, forKey: Key.randomLength)
        defaults.set(pinLength, forKey: Key.pinLength)
    }
}
