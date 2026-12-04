import AppKit
import SwiftUI

/// The keys a floating window handles itself, before any text field sees them.
enum PanelKey {
    case up, down, escape
    /// `↵`: the main action.
    case confirm
    /// `⌘↵`: the second action.
    case alternate
    /// `⌘S`.
    case sync

    /// Reads a key press. Returns nil for any key the window leaves alone.
    init?(_ event: NSEvent) {
        guard event.type == .keyDown else { return nil }
        let held = event.modifierFlags.intersection([.command, .option, .control, .shift])
        // Special keys are named by `specialKey`; letters by what they type,
        // so `⌘S` is the S key on every keyboard layout.
        switch (event.specialKey, event.charactersIgnoringModifiers?.lowercased(), held) {
        case (.upArrow, _, []): self = .up
        case (.downArrow, _, []): self = .down
        case (.carriageReturn, _, []), (.enter, _, []): self = .confirm
        case (.carriageReturn, _, .command), (.enter, _, .command): self = .alternate
        case (_, "\u{1b}", []): self = .escape
        case (_, "s", .command): self = .sync
        default: return nil
        }
    }
}

/// A window that floats above every app, like Spotlight.
///
/// It is an `NSPanel`, AppKit's window for tools. Three choices matter:
/// - `.borderless`: no title bar, no rounded corners. The shape is ours.
/// - `.nonactivatingPanel`: it takes the keyboard without bringing Chjave to
///   the front, so the app you were in stays the active one.
/// - It hides as soon as it loses the keyboard: click elsewhere, it is gone.
final class FloatingPanel: NSPanel {
    /// Called for the keys of `PanelKey`. Return false to let the key through.
    var onKey: ((PanelKey) -> Bool)?
    /// Called for `⌘` plus a character, with that character in lower case
    /// (`NSEvent.shortcutCharacter`: `⌘1` is the 1 key on every layout).
    /// Return false to let the key through.
    var onCommand: ((String) -> Bool)?
    /// Set to false for a window that only shows something, such as a banner.
    var takesKeyboard = true

    init(content: some View) {
        super.init(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true)
        let hosting = NSHostingView(rootView: content)
        contentView = hosting
        setContentSize(hosting.fittingSize)

        isFloatingPanel = true
        level = .floating
        // Visible on every desktop, and above an app in full screen.
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
        isOpaque = false
        backgroundColor = .clear
        hasShadow = true
        animationBehavior = .none
        isReleasedWhenClosed = false
    }

    /// A borderless window refuses the keyboard unless told otherwise.
    override var canBecomeKey: Bool { takesKeyboard }

    override func sendEvent(_ event: NSEvent) {
        // While an input method is composing (accents, Japanese…), arrows and
        // Escape belong to it.
        let isComposing = (firstResponder as? NSTextView)?.hasMarkedText() ?? false
        if !isComposing, let key = PanelKey(event), onKey?(key) == true {
            return
        }
        if event.type == .keyDown,
            event.modifierFlags.intersection([.command, .option, .control, .shift]) == .command,
            let character = event.shortcutCharacter,
            onCommand?(character) == true
        {
            return
        }
        super.sendEvent(event)
    }

    override func resignKey() {
        super.resignKey()
        if takesKeyboard { orderOut(nil) }
    }

    /// Resizes the window to what its content asks for, keeping its top edge.
    func fitContent() {
        guard let size = contentView?.fittingSize, size != frame.size else { return }
        let top = frame.maxY
        setFrame(NSRect(x: frame.minX, y: top - size.height, width: size.width, height: size.height), display: true)
    }
}
