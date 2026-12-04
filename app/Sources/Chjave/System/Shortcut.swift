import AppKit

extension NSEvent {
    /// The character a `⌘` shortcut is matched on, in lower case.
    ///
    /// For the row of digits it is the digit, with or without Shift: on a
    /// French keyboard that row types `&é"'(` and `⌘1` would never match.
    /// For any other key it is what the key types, so `⌘S` is the S key on
    /// every keyboard layout.
    var shortcutCharacter: String? {
        Self.digitRow[keyCode] ?? charactersIgnoringModifiers?.lowercased()
    }

    /// The position codes of the digit row. A position code names a place
    /// on the keyboard, not a character: it is the same on every layout.
    private static let digitRow: [UInt16: String] = [
        18: "1", 19: "2", 20: "3", 21: "4", 23: "5", 22: "6", 26: "7", 28: "8", 25: "9", 29: "0",
    ]
}
