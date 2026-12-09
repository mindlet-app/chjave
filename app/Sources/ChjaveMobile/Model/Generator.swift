import ChjaveCore
import Foundation
import Observation

/// How passwords are made: a recipe chosen once and kept, the same as on
/// the Mac. The password itself comes from the core, from the system's
/// secure random source.
@MainActor
@Observable
final class Generator {
    enum Kind: String, CaseIterable, Identifiable {
        case random, pin
        var id: Self { self }
    }

    var kind: Kind { didSet { save() } }
    var digits: Bool { didSet { save() } }
    var symbols: Bool { didSet { save() } }
    var avoidLookalikes: Bool { didSet { save() } }
    private var randomLength: Int { didSet { save() } }
    private var pinLength: Int { didSet { save() } }

    private let defaults: UserDefaults

    private enum Key {
        static let kind = "generator.kind"
        static let digits = "generator.digits"
        static let symbols = "generator.symbols"
        static let avoidLookalikes = "generator.avoidLookalikes"
        static let randomLength = "generator.length"
        static let pinLength = "generator.pinLength"
    }

    init(defaults: UserDefaults = .standard) {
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

    /// As a `Double`, for the slider.
    var length: Double {
        get { Double(kind == .random ? randomLength : pinLength) }
        set {
            let clamped = min(max(Int(newValue.rounded()), lengthRange.lowerBound), lengthRange.upperBound)
            if kind == .random { randomLength = clamped } else { pinLength = clamped }
        }
    }

    var lengthRange: ClosedRange<Int> { kind == .random ? 8...64 : 4...12 }

    var recipe: PasswordRecipe {
        switch kind {
        case .random:
            .random(length: UInt32(randomLength), digits: digits, symbols: symbols, avoidLookalikes: avoidLookalikes)
        case .pin:
            .pin(length: UInt32(pinLength))
        }
    }

    func make() -> GeneratedPassword {
        generatePassword(recipe: recipe)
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
