import ChjaveCore
import Foundation
import Observation

/// How passwords are generated: a recipe chosen once and kept. It is the same
/// in a new entry and in an entry being edited, and it survives a relaunch:
/// most people set it once and never touch it again.
///
/// The password itself is made by the core, from the system's secure random
/// source.
@MainActor
@Observable
public final class GeneratorSettings {
    public enum Kind: String, CaseIterable, Identifiable, Sendable {
        case random, pin

        public var id: Self { self }

        var lengths: ClosedRange<Int> { self == .random ? 8...64 : 4...12 }
        var usualLength: Int { self == .random ? 20 : 6 }
    }

    public var kind: Kind { didSet { defaults.set(kind.rawValue, forKey: Key.kind) } }
    public var digits: Bool { didSet { defaults.set(digits, forKey: Key.digits) } }
    public var symbols: Bool { didSet { defaults.set(symbols, forKey: Key.symbols) } }
    public var avoidLookalikes: Bool { didSet { defaults.set(avoidLookalikes, forKey: Key.avoidLookalikes) } }
    private var lengths: [Kind: Int]

    @ObservationIgnored private let defaults: UserDefaults

    /// Never renamed: the recipes already chosen are kept under these.
    private enum Key {
        static let kind = "generator.kind"
        static let digits = "generator.digits"
        static let symbols = "generator.symbols"
        static let avoidLookalikes = "generator.avoidLookalikes"

        static func length(_ kind: Kind) -> String { kind == .random ? "generator.length" : "generator.pinLength" }
    }

    public init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        kind = defaults.string(forKey: Key.kind).flatMap(Kind.init) ?? .random
        digits = defaults.object(forKey: Key.digits) as? Bool ?? true
        symbols = defaults.object(forKey: Key.symbols) as? Bool ?? true
        avoidLookalikes = defaults.object(forKey: Key.avoidLookalikes) as? Bool ?? false
        lengths = Dictionary(
            uniqueKeysWithValues: Kind.allCases.map { kind in
                let kept = defaults.integer(forKey: Key.length(kind))
                return (kind, kind.lengths.contains(kept) ? kept : kind.usualLength)
            })
    }

    public var lengthRange: ClosedRange<Int> { kind.lengths }

    /// The length of the kind chosen, kept inside its range.
    public var length: Int {
        get { lengths[kind] ?? kind.usualLength }
        set {
            lengths[kind] = min(max(newValue, lengthRange.lowerBound), lengthRange.upperBound)
            defaults.set(length, forKey: Key.length(kind))
        }
    }

    public var recipe: PasswordRecipe {
        switch kind {
        case .random:
            .random(length: UInt32(length), digits: digits, symbols: symbols, avoidLookalikes: avoidLookalikes)
        case .pin: .pin(length: UInt32(length))
        }
    }

    /// A new password, with the exact count of its bits.
    public func make() -> GeneratedPassword { generatePassword(recipe: recipe) }
}
