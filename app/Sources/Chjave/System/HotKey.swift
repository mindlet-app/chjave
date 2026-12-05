import AppKit
import Carbon.HIToolbox

/// A global shortcut as the person chose it: a place on the keyboard and
/// the modifiers held with it.
struct HotKey: Equatable {
    /// A position code, such as `kVK_Space`: the same key on every layout.
    var keyCode: Int
    /// Carbon modifiers, such as `optionKey`.
    var modifiers: Int

    /// `⌥Space`, the shortcut Chjave ships with.
    static let standard = HotKey(keyCode: kVK_Space, modifiers: optionKey)

    init(keyCode: Int, modifiers: Int) {
        self.keyCode = keyCode
        self.modifiers = modifiers
    }

    /// Reads a key press as a shortcut. Nil without `⌘`, `⌥` or `⌃`: a
    /// letter alone, or with Shift, has to stay a letter in every app.
    init?(_ event: NSEvent) {
        guard event.type == .keyDown else { return nil }
        var modifiers = 0
        for (flag, carbon) in Self.modifierPairs where event.modifierFlags.contains(flag) { modifiers |= carbon }
        guard modifiers & (cmdKey | optionKey | controlKey) != 0 else { return nil }
        self.init(keyCode: Int(event.keyCode), modifiers: modifiers)
    }

    /// The keys to draw, one per cap: `["⌥", "Space"]`.
    var keys: [String] {
        Self.modifierPairs.filter { modifiers & $0.carbon != 0 }.map { Self.symbols[$0.carbon] ?? "" } + [keyName]
    }

    /// The shortcut in one piece, as a sentence writes it: `⌥ Space`, `⌃⌘K`.
    var label: String {
        let held = keys.dropLast().joined()
        // A key with a name takes a space before it; a single sign does not.
        return keyName.count > 1 ? held + " " + keyName : held + keyName
    }

    /// What is printed on the key.
    private var keyName: String {
        if keyCode == kVK_Space { return String(localized: .keySpace).capitalized }
        if let name = Self.names[keyCode] { return name }
        return Self.character(at: keyCode)?.uppercased() ?? "#\(keyCode)"
    }

    /// In the order macOS writes them: ⌃⌥⇧⌘.
    private static let modifierPairs: [(flag: NSEvent.ModifierFlags, carbon: Int)] = [
        (.control, controlKey), (.option, optionKey), (.shift, shiftKey), (.command, cmdKey),
    ]

    private static let symbols = [controlKey: "⌃", optionKey: "⌥", shiftKey: "⇧", cmdKey: "⌘"]

    /// The keys that type nothing, or nothing one can read.
    private static let names: [Int: String] = [
        kVK_Return: "↵", kVK_ANSI_KeypadEnter: "⌅", kVK_Tab: "⇥", kVK_Delete: "⌫", kVK_ForwardDelete: "⌦",
        kVK_Escape: "Esc", kVK_LeftArrow: "←", kVK_RightArrow: "→", kVK_UpArrow: "↑", kVK_DownArrow: "↓",
        kVK_Home: "↖", kVK_End: "↘", kVK_PageUp: "⇞", kVK_PageDown: "⇟",
        kVK_F1: "F1", kVK_F2: "F2", kVK_F3: "F3", kVK_F4: "F4", kVK_F5: "F5", kVK_F6: "F6",
        kVK_F7: "F7", kVK_F8: "F8", kVK_F9: "F9", kVK_F10: "F10", kVK_F11: "F11", kVK_F12: "F12",
    ]

    /// What the key at `keyCode` types on the keyboard layout in use. A
    /// position code is not a character: the same place types Q on a US
    /// keyboard and A on a French one.
    private static func character(at keyCode: Int) -> String? {
        guard let source = TISCopyCurrentKeyboardLayoutInputSource()?.takeRetainedValue(),
            let property = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData)
        else { return nil }
        let layout = Unmanaged<CFData>.fromOpaque(property).takeUnretainedValue() as Data
        var deadKeys: UInt32 = 0
        var length = 0
        var characters = [UniChar](repeating: 0, count: 4)
        let status = layout.withUnsafeBytes { bytes in
            UCKeyTranslate(
                bytes.bindMemory(to: UCKeyboardLayout.self).baseAddress, UInt16(keyCode), UInt16(kUCKeyActionDisplay),
                0, UInt32(LMGetKbdType()), OptionBits(kUCKeyTranslateNoDeadKeysBit), &deadKeys, characters.count,
                &length, &characters)
        }
        guard status == noErr, length > 0 else { return nil }
        let text = String(utf16CodeUnits: characters, count: length).trimmingCharacters(in: .whitespacesAndNewlines)
        return text.isEmpty ? nil : text
    }
}
