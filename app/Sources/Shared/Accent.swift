import Observation
import SwiftUI

/// The colour of selection and of the action about to happen, chosen in
/// the settings. Every other colour is the same for everyone.
///
/// Each accent is three roles exported from `design/kit.py` into
/// `Assets.xcassets/Accents/<accent>/`, light and dark. The code names only
/// the roles (`Color.highlight`…): changing the accent is reading another set.
enum Accent: String, CaseIterable, Sendable {
    case violet, blue, green, graphite

    /// Chjave's own.
    static let standard = Accent.violet

    /// The colour of one role of this accent, light or dark with the window.
    func color(_ role: String) -> Color {
        Color("\(rawValue)/\(role)", bundle: .main)
    }
}

/// The accent in use. Views that draw a role read it, so they draw again
/// when it changes.
@Observable
final class AccentChoice: @unchecked Sendable {
    static let shared = AccentChoice()

    var accent = Accent.standard
}

extension Color {
    /// Selection, the action about to happen.
    static var highlight: Color { AccentChoice.shared.accent.color("Highlight") }
    /// Text and marks on `highlight`.
    static var onHighlight: Color { AccentChoice.shared.accent.color("OnHighlight") }
    /// The accent on an inverted background: a banner, the sign.
    static var highlightOnInverse: Color { AccentChoice.shared.accent.color("HighlightOnInverse") }
}

extension ShapeStyle where Self == Color {
    static var highlight: Color { Color.highlight }
    static var onHighlight: Color { Color.onHighlight }
    static var highlightOnInverse: Color { Color.highlightOnInverse }
}
