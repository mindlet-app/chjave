import AppKit
import Observation

/// What Chjave put in the clipboard, and when it takes it back.
///
/// A secret is copied "concealed": a type that clipboard managers agree to
/// skip (nspasteboard.org), so it never lands in a history. It is cleared
/// after 45 seconds, but only if the clipboard still holds it: if you copied
/// something else meanwhile, Chjave leaves that alone.
@MainActor
@Observable
final class ClipboardModel {
    enum Kind: Equatable {
        case password, otp, username
    }

    /// What the banner at the top of the screen says.
    enum Banner: Equatable {
        case copied(Copy)
        case cleared
    }

    struct Copy: Equatable {
        let kind: Kind
        /// The entry it comes from: "mindlet/github".
        let entryPath: String
        /// Shown as is in the banner. Only for what is not secret.
        let visibleValue: String?
        let copiedAt: Date
        /// When Chjave clears it. Nil for what is not secret.
        let expiresAt: Date?
    }

    private(set) var banner: Banner?
    /// True while a window in front already says what was copied, in its
    /// footer. The banner at the top of the screen would only repeat it.
    var isShownInWindow = false

    /// How long a password stays in the clipboard.
    static let passwordLifetime: TimeInterval = 45

    private let pasteboard: NSPasteboard
    /// The pasteboard counts every change. Remembering the count of our own
    /// write is how we know, later, that nobody wrote after us.
    private var ownChangeCount: Int?
    private var expiry: Task<Void, Never>?

    private static let concealed = NSPasteboard.PasteboardType("org.nspasteboard.ConcealedType")

    init(pasteboard: NSPasteboard = .general) {
        self.pasteboard = pasteboard
    }

    /// Copies a secret and schedules its removal after `lifetime` seconds.
    func copySecret(_ value: String, kind: Kind, entryPath: String, lifetime: TimeInterval) {
        write(value, concealed: true)
        let now = Date.now
        banner = .copied(
            Copy(
                kind: kind, entryPath: entryPath, visibleValue: nil, copiedAt: now,
                expiresAt: now.addingTimeInterval(lifetime)))
        expiry = Task { [weak self] in
            try? await Task.sleep(for: .seconds(lifetime))
            guard !Task.isCancelled else { return }
            self?.clearIfOurs()
        }
    }

    /// Copies something that is not secret, such as a username. It stays.
    func copyPlain(_ value: String, kind: Kind, entryPath: String) {
        write(value, concealed: false)
        banner = .copied(
            Copy(kind: kind, entryPath: entryPath, visibleValue: value, copiedAt: .now, expiresAt: nil))
        expiry = Task { [weak self] in
            try? await Task.sleep(for: .seconds(4))
            guard !Task.isCancelled else { return }
            self?.banner = nil
        }
    }

    /// Clears the clipboard now, if it still holds what Chjave copied.
    func clearIfOurs() {
        expiry?.cancel()
        guard let ownChangeCount else {
            banner = nil
            return
        }
        self.ownChangeCount = nil
        guard pasteboard.changeCount == ownChangeCount else {
            // Someone copied something else: not ours to clear, nothing to say.
            banner = nil
            return
        }
        pasteboard.clearContents()
        banner = .cleared
        expiry = Task { [weak self] in
            try? await Task.sleep(for: .seconds(2.5))
            guard !Task.isCancelled else { return }
            self?.banner = nil
        }
    }

    /// Hides the banner. The clipboard keeps its content and its deadline.
    func dismissBanner() {
        if case .cleared = banner { expiry?.cancel() }
        banner = nil
    }

    private func write(_ value: String, concealed: Bool) {
        expiry?.cancel()
        pasteboard.clearContents()
        pasteboard.setString(value, forType: .string)
        if concealed {
            pasteboard.setString("", forType: Self.concealed)
            ownChangeCount = pasteboard.changeCount
        } else {
            ownChangeCount = nil
        }
    }
}
