import AppKit

/// A regular window of Chjave. It reads every key press before the text
/// fields do, and offers it to its model: one place decides what a key
/// does, whether the keyboard is in a field or not.
///
/// The shortcuts listed in the menu bar never arrive here: AppKit offers a
/// `⌘` key to the menu first (see `MainMenu`). A window only answers what
/// the menu does not list, or does not allow right now.
final class KeyedWindow: NSWindow {
    /// Return false to let the key through.
    var onKey: ((KeyStroke) -> Bool)?
    /// Offered the key press as it came, before `onKey` and before the menu
    /// bar: for the rare case a `KeyStroke` says too little, such as
    /// recording a shortcut, or a key that must win over the menu bar.
    var onRawKey: ((NSEvent) -> Bool)?

    /// AppKit offers a `⌘` key here first, then to the menu bar.
    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        if event.type == .keyDown, onRawKey?(event) == true { return true }
        return super.performKeyEquivalent(with: event)
    }

    override func sendEvent(_ event: NSEvent) {
        // While an input method is composing (accents, Japanese…), arrows,
        // Return and Escape belong to it.
        let isComposing = (firstResponder as? NSTextView)?.hasMarkedText() ?? false
        if !isComposing, event.type == .keyDown {
            if KeyStroke(event)?.key == .escape, OpenInfo.close() { return }
            if onRawKey?(event) == true { return }
            if let stroke = KeyStroke(event), onKey?(stroke) == true { return }
        }
        super.sendEvent(event)
    }
}
