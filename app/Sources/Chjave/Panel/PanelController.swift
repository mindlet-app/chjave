import AppKit
import ChjaveCore
import SwiftUI

/// Shows and hides the search panel, and turns its keys into actions:
/// move the selection, copy the password, copy the two-factor code.
@MainActor
final class PanelController {
    let panel: FloatingPanel
    let model = PanelModel()
    private let services: Services
    /// `⌘N`: create an entry, named after what was typed. `⌘O`: open the
    /// main window. Both live there. `⌘,`: open the settings.
    var onNewEntry: ((String) -> Void)?
    var onOpenApp: (() -> Void)?
    var onSettings: (() -> Void)?

    init(services: Services) {
        self.services = services
        panel = FloatingPanel(content: PanelView(model: model, vault: services.vault, lock: services.lock))
        model.onToggleFavorite = { [weak self] in self?.toggleFavorite($0) }
        panel.isMovableByWindowBackground = true
        panel.onKey = { [weak self] key in self?.handle(key) ?? false }
        panel.onCommand = { [weak self] character in self?.handle(command: character) ?? false }
    }

    func toggle() {
        if panel.isVisible { hide() } else { show() }
    }

    /// Opens the panel with an empty field and a fresh read of the store.
    func show() {
        model.reset()
        services.lock.lockIfIdle()
        Task { await services.vault.reload() }
        place()
        panel.makeKeyAndOrderFront(nil)
    }

    func hide() {
        panel.orderOut(nil)
    }

    private func handle(_ key: PanelKey) -> Bool {
        switch key {
        case .up: model.moveSelection(by: -1)
        case .down: model.moveSelection(by: 1)
        case .escape: hide()
        case .confirm: if let entry = model.selectedEntry { copy(.password, of: entry) }
        case .alternate: if let entry = model.selectedEntry { copy(.otp, of: entry) }
        case .sync: Task { await services.vault.synchronize() }
        }
        return true
    }

    /// `⌘` plus a letter. False for a letter the panel has no use for:
    /// `⌘V` still pastes in the search field.
    private func handle(command character: String) -> Bool {
        switch character {
        case "n":
            // What was searched and not found is most likely the new name.
            let name = model.hits.isEmpty ? model.query.trimmingCharacters(in: .whitespaces) : ""
            hide()
            onNewEntry?(name)
        case "d": if let entry = model.selectedEntry { toggleFavorite(entry) }
        case "o":
            hide()
            onOpenApp?()
        case ",":
            hide()
            onSettings?()
        default: return false
        }
        return true
    }

    /// Pins an entry, or takes the pin away. The selection stays on it.
    private func toggleFavorite(_ entry: Entry) {
        Task {
            await services.vault.setFavorite(entry.path, !entry.isFavorite)
            model.follow(entry.path, in: services.vault.entries)
        }
    }

    /// Decrypts an entry and puts its password, or its two-factor code, in
    /// the clipboard. On success the panel closes and the island says what was
    /// copied. On failure the panel opens and says why.
    func copy(_ kind: ClipboardModel.Kind, of entry: Entry) {
        guard !model.isWorking else { return }
        model.isWorking = true
        model.failure = nil
        Task {
            defer { model.isWorking = false }
            do {
                // The system dialog, then GnuPG's, may take the keyboard:
                // the panel hides by itself and comes back only on failure.
                guard await services.lock.ensureUnlocked() else { return }
                let secret = try await services.vault.read(entry.path)
                switch kind {
                case .otp:
                    guard let uri = secret.otpUri else { throw VaultError.NoOtp }
                    let code = try otpCode(uri: uri, unixSeconds: UInt64(Date.now.timeIntervalSince1970))
                    services.clipboard.copySecret(
                        code.code, kind: .otp, entryPath: entry.path, lifetime: TimeInterval(code.remaining))
                case .password, .username, .export, .reference, .commit:
                    services.clipboard.copySecret(
                        secret.password, kind: .password, entryPath: entry.path,
                        lifetime: services.settings.clipboardLifetime)
                }
                hide()
                await services.vault.markUsed(entry.path)
            } catch {
                model.failure = Failure(error)
                if !panel.isVisible {
                    place()
                    panel.makeKeyAndOrderFront(nil)
                }
            }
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
