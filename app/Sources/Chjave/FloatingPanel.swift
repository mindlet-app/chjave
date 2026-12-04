import AppKit
import Carbon.HIToolbox
import SwiftUI

/// The keys the panel handles itself, before the search field sees them.
enum PanelKey {
    case up, down, escape

    /// Reads a key press. Returns nil for any key the panel leaves alone.
    init?(_ event: NSEvent) {
        let held = event.modifierFlags.intersection([.command, .option, .control, .shift])
        guard event.type == .keyDown, held.isEmpty else { return nil }
        switch Int(event.keyCode) {
        case kVK_UpArrow: self = .up
        case kVK_DownArrow: self = .down
        case kVK_Escape: self = .escape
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
    /// Called for the keys of `PanelKey`.
    var onKey: ((PanelKey) -> Void)?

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
        isMovableByWindowBackground = true
        animationBehavior = .none
        isReleasedWhenClosed = false
    }

    /// A borderless window refuses the keyboard unless told otherwise.
    override var canBecomeKey: Bool { true }

    override func sendEvent(_ event: NSEvent) {
        // While an input method is composing (accents, Japanese…), arrows and
        // Escape belong to it.
        let isComposing = (firstResponder as? NSTextView)?.hasMarkedText() ?? false
        if !isComposing, let key = PanelKey(event) {
            onKey?(key)
        } else {
            super.sendEvent(event)
        }
    }

    override func resignKey() {
        super.resignKey()
        orderOut(nil)
    }
}

/// Shows and hides the panel, and turns its keys into actions on the model.
@MainActor
final class PanelController {
    let panel: FloatingPanel
    private let store: StoreModel

    init(store: StoreModel) {
        self.store = store
        panel = FloatingPanel(content: PanelView(store: store))
        panel.onKey = { [weak self] key in self?.handle(key) }
    }

    func toggle() {
        if panel.isVisible { hide() } else { show() }
    }

    /// Opens the panel with an empty field and a fresh read of the store.
    func show() {
        store.query = ""
        Task { await store.reload() }
        place()
        panel.makeKeyAndOrderFront(nil)
    }

    func hide() {
        panel.orderOut(nil)
    }

    private func handle(_ key: PanelKey) {
        switch key {
        case .up: store.moveSelection(by: -1)
        case .down: store.moveSelection(by: 1)
        case .escape: hide()
        }
    }

    /// Centres the panel on the screen under the pointer, a little above the
    /// middle, where the eye already is.
    private func place() {
        let pointer = NSEvent.mouseLocation
        let screen = NSScreen.screens.first { $0.frame.contains(pointer) } ?? NSScreen.main
        guard let area = screen?.visibleFrame else { return }
        let size = panel.frame.size
        let origin = NSPoint(
            x: (area.midX - size.width / 2).rounded(),
            y: (area.midY - size.height / 2 + area.height * 0.12).rounded())
        panel.setFrameOrigin(origin)
    }
}
