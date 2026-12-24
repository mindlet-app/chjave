import SwiftUI
import UniformTypeIdentifiers

/// Copies a secret to the clipboard of this iPhone only.
///
/// `localOnly`: Universal Clipboard never sends it to a Mac or an iPad.
/// `expirationDate`: iOS itself empties it after the delay, even if Chjave
/// was quit in the meantime.
enum Clipboard {
    static func copy(_ value: String, for seconds: Int) {
        UIPasteboard.general.setItems(
            [[UTType.utf8PlainText.identifier: value]],
            options: [
                .localOnly: true,
                .expirationDate: Date.now.addingTimeInterval(TimeInterval(seconds)),
            ]
        )
    }

    static func clear() {
        UIPasteboard.general.items = []
    }
}

/// What the banner says after a copy: what is in the clipboard, of which
/// entry, until when. Never the value itself.
struct CopyNotice: Equatable, Identifiable {
    enum Kind {
        case password, code, username, address
    }

    let id = UUID()
    let kind: Kind
    let path: String
    let until: Date
}
