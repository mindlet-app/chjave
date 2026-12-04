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

/// Draws the menu bar icon: a square, like the sign, with one mark per
/// state. One colour only: macOS tints menu bar icons itself, light or dark,
/// to suit the wallpaper. So the state is read from the shape.
enum StatusIcon {
    static func image(_ state: StatusIconState) -> NSImage {
        // "Waiting" adds a small square beside the box.
        let size = NSSize(width: state == .waiting ? 25 : 18, height: 18)
        let image = NSImage(size: size, flipped: true) { _ in
            NSColor.black.set()
            let box = NSBezierPath(rect: NSRect(x: 0.75, y: 0.75, width: 16.5, height: 16.5))
            box.lineWidth = 1.5
            box.stroke()

            switch state {
            case .idle:
                NSRect(x: 6, y: 6, width: 6, height: 6).fill()
            case .waiting:
                NSRect(x: 6, y: 6, width: 6, height: 6).fill()
                NSRect(x: 20, y: 0, width: 5, height: 5).fill()
            case .syncing:
                NSImage(resource: .Icons.sync).draw(in: NSRect(x: 3, y: 3, width: 12, height: 12))
            case .locked:
                NSImage(resource: .Icons.lock).draw(in: NSRect(x: 3, y: 3, width: 12, height: 12))
            case .alert:
                let mark = NSAttributedString(
                    string: "!",
                    attributes: [.font: NSFont.monospacedSystemFont(ofSize: 11, weight: .bold)])
                let bounds = mark.size()
                mark.draw(at: NSPoint(x: (18 - bounds.width) / 2, y: (18 - bounds.height) / 2))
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

        let view = MenuView(model: model, vault: services.vault, lock: services.lock)
        menu.contentView = NSHostingView(rootView: view)
        menu.onKey = { [weak self] key in self?.handle(key) ?? false }
        menu.onCommand = { [weak self] character in self?.model.runShortcut(character, recents: self?.recents ?? []) ?? false }

        item.button?.target = self
        item.button?.action = #selector(toggle)
        item.button?.setAccessibilityLabel("Chjave")
        observe()
        refreshIcon()
        #if DEBUG
            DebugDriver.windows["menu"] = menu
            DebugDriver.actions["menu"] = { [weak self] in self?.toggle() }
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
        case .up: model.move(by: -1, among: MenuModel.fixedRows + recents.count)
        case .down: model.move(by: 1, among: MenuModel.fixedRows + recents.count)
        case .confirm: model.runSelected(recents: recents)
        case .escape: menu.orderOut(nil)
        case .sync: model.run(model.actions.sync)
        case .alternate: return false
        }
        return true
    }

    private var recents: [Entry] {
        services.vault.recents(limit: MenuView.recentCount)
    }

    /// Redraws the icon and resizes the menu when what they show changes.
    private func observe() {
        withObservationTracking {
            _ = services.vault.syncBadge
            _ = services.vault.failure
            _ = services.lock.isLocked
            _ = services.vault.entries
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
        item.button?.image = StatusIcon.image(state)
    }
}
