import AppKit
import ChjaveCore
import SwiftUI

/// What the menu bar icon says, by its shape.
enum StatusIconState: Equatable {
    /// All is well.
    case idle
    case syncing
    /// Changes are waiting to be sent.
    case waiting
    case locked
    /// Something needs a look: a conflict, a store that cannot be read.
    case alert
}

/// Draws the menu bar icon: the sign of Chjave, with what changes in it
/// telling the state. One colour only: macOS tints menu bar icons itself,
/// light or dark, to suit the wallpaper. So the state is read from the shape.
///
/// The sign is 8 units of 2 points, with a margin of 1 point: 18 points,
/// the height macOS gives a menu bar icon.
enum StatusIcon {
    /// `isMarked` adds a short line under the small square of "waiting", or
    /// where it would be: a key to renew. It can come with any state.
    static func image(_ state: StatusIconState, isMarked: Bool = false) -> NSImage {
        // "Waiting" adds a small square beside the sign.
        let size = NSSize(width: state == .waiting || isMarked ? 24 : 18, height: 18)
        let image = NSImage(size: size, flipped: true) { _ in
            let u: CGFloat = 2
            let origin = CGPoint(x: 1, y: 1)
            func square(_ x: CGFloat, _ y: CGFloat, _ side: CGFloat) {
                NSRect(x: origin.x + x * u, y: origin.y + y * u, width: side * u, height: side * u).fill()
            }
            NSColor.black.set()
            // Locked: the door is shut.
            let c = Mark.c(unit: u, origin: origin, door: state != .locked)
            NSBezierPath(cgPath: c.cgPath).fill()
            if isMarked { NSRect(x: 20, y: 15, width: 4, height: 2).fill() }

            switch state {
            case .idle, .locked:
                square(3, 3, 2)
            case .waiting:
                square(3, 3, 2)
                NSRect(x: 20, y: 1, width: 4, height: 4).fill()
            case .syncing:
                // The secret is in the doorway: something is going out or coming in.
                square(6, 3, 2)
            case .alert:
                let mark = NSAttributedString(
                    string: "!",
                    attributes: [.font: NSFont.monospacedSystemFont(ofSize: 8, weight: .heavy)])
                let bounds = mark.size()
                mark.draw(at: NSPoint(x: origin.x + 4 * u - bounds.width / 2, y: origin.y + 4 * u - bounds.height / 2))
            }
            return true
        }
        image.isTemplate = true
        return image
    }
}

/// The menu bar item and the menu that opens under it.
///
/// The item is AppKit's `NSStatusItem`. The menu is not a system menu: it is
/// a small floating window of ours, so it can show the sync state and the
/// recent entries in the same language as the rest of the interface.
@MainActor
final class StatusItemController {
    private let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
    private let menu: FloatingPanel
    private let model = MenuModel()
    private let services: Services

    init(services: Services, actions: MenuActions) {
        self.services = services
        menu = FloatingPanel(content: EmptyView())
        model.actions = actions
        // Every action closes the menu first.
        model.close = { [weak menu] in menu?.orderOut(nil) }

        let view = MenuView(
            model: model, vault: services.vault, lock: services.lock, hotKey: services.hotKey,
            updates: services.updates, expiry: services.expiry)
        menu.contentView = NSHostingView(rootView: view)
        menu.onKey = { [weak self] key in self?.handle(key) ?? false }
        menu.onCommand = { [weak self] character in self?.model.runShortcut(character, entries: self?.entries ?? []) ?? false }

        item.button?.target = self
        item.button?.action = #selector(toggle)
        item.button?.setAccessibilityLabel("Chjave")
        observe()
        refreshIcon()
        #if DEBUG
            DebugDriver.windows["menu"] = menu
            DebugDriver.actions["menu"] = { [weak self] in self?.toggle() }
            // "icon:/a/b.png" draws the icon of the menu bar, eight times its size.
            DebugDriver.commands["icon"] = { [weak self] in self?.drawIcon(to: $0) }
            DebugDriver.facts["menu"] = { [weak self] in
                [
                    "visible": self?.menu.isVisible ?? false, "key": self?.menu.isKeyWindow ?? false,
                    "selection": self?.model.selection ?? -1,
                ]
            }
        #endif
    }

    @objc private func toggle() {
        if menu.isVisible {
            menu.orderOut(nil)
            return
        }
        guard let button = item.button, let window = button.window else { return }
        model.selection = 0
        model.favoriteLimit = QuickEntries.limit(in: (window.screen ?? .main)?.visibleFrame.height ?? 0)
        Task { await services.vault.reload() }
        menu.setContentSize(menu.contentView?.fittingSize ?? .zero)
        let anchor = window.convertToScreen(button.convert(button.bounds, to: nil))
        menu.setFrameOrigin(NSPoint(x: anchor.minX, y: anchor.minY - menu.frame.height - 4))
        menu.makeKeyAndOrderFront(nil)
        // The click that opened the menu is still being handled, by the
        // window of the menu bar. Once it is over, take the keyboard again.
        DispatchQueue.main.async { [menu] in
            if menu.isVisible { menu.makeKey() }
        }
    }

    private func handle(_ key: PanelKey) -> Bool {
        switch key {
        case .up: model.move(by: -1, among: MenuModel.fixedRows + entries.count)
        case .down: model.move(by: 1, among: MenuModel.fixedRows + entries.count)
        case .confirm: model.runSelected(entries: entries)
        case .escape: menu.orderOut(nil)
        case .sync: model.run(model.actions.sync)
        case .alternate: return false
        }
        return true
    }

    /// The entries on the menu, in the order of their lines.
    private var entries: [Entry] {
        QuickEntries(vault: services.vault, favoriteLimit: model.favoriteLimit).all
    }

    /// Redraws the icon and resizes the menu when what they show changes.
    private func observe() {
        withObservationTracking {
            _ = services.vault.syncBadge
            _ = services.vault.failure
            _ = services.lock.isLocked
            _ = services.vault.entries
            _ = services.updates.state
            _ = services.expiry.isPressing
            _ = services.expiry.summary
        } onChange: { [weak self] in
            Task { @MainActor in
                self?.refreshIcon()
                self?.menu.fitContent()
                self?.observe()
            }
        }
    }

    private func refreshIcon() {
        let state: StatusIconState =
            if services.vault.failure != nil {
                .alert
            } else if services.lock.isLocked {
                .locked
            } else {
                switch services.vault.syncBadge {
                case .syncing: .syncing
                case .toSend, .offline: .waiting
                case .conflict, .failed: .alert
                case .upToDate, .localOnly: .idle
                }
            }
        let isMarked = services.expiry.isPressing
        item.button?.image = StatusIcon.image(state, isMarked: isMarked)
        // What the mark means, for the pointer and for VoiceOver.
        let meaning = isMarked ? services.expiry.summary.map { String(localized: $0) } : nil
        item.button?.toolTip = meaning
        item.button?.setAccessibilityHelp(meaning)
    }

    #if DEBUG
        private func drawIcon(to path: String) {
            guard let image = item.button?.image else { return }
            let size = NSSize(width: image.size.width * 8, height: image.size.height * 8)
            let large = NSImage(size: size, flipped: false) { frame in
                NSColor.white.setFill()
                frame.fill()
                image.draw(in: frame)
                return true
            }
            guard let data = large.tiffRepresentation, let bitmap = NSBitmapImageRep(data: data) else { return }
            try? bitmap.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: path))
        }
    #endif
}
