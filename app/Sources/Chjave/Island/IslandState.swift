import Foundation
import Observation

/// What the island shows, and how much room it takes.
@MainActor
@Observable
final class IslandState {
    enum Phase: Equatable {
        /// Nothing to say. On a notch the island is the notch; elsewhere it
        /// is not there.
        case hidden
        /// Something was just copied: the island opens and says what.
        case announcing
        /// The clipboard still holds a secret: two small signs around the
        /// notch, and the time left.
        case counting
    }

    /// Something other than the clipboard to say: a sync that brought
    /// changes, a conflict, the lock. It takes the island for a moment.
    struct Notice: Equatable {
        enum Tone { case plain, warning }
        /// What a click on the island does while it says this.
        enum Action { case none, openSync }

        let id = UUID()
        let title: String
        let detail: String
        var tone: Tone = .plain
        var action: Action = .none

        static func == (a: Notice, b: Notice) -> Bool { a.id == b.id }
    }

    /// Kept while the island closes, so the words do not leave first.
    var banner: ClipboardModel.Banner?
    var notice: Notice?
    /// The pointer is on the island and a click there would do something.
    var isHovered = false
    var phase: Phase = .hidden
    /// The notch the island grows from. Where the screen has none, a notch
    /// with no width and the height of the menu bar.
    var notch = CGSize(width: 0, height: IslandMetrics.barHeight)
    var hasNotch = false

    /// How long the island stays open after a copy: time to read two short
    /// lines.
    static let announcement: TimeInterval = 2.5
    /// How long a notice stays: a little more, so it can be clicked.
    static let noticeTime: TimeInterval = 4

    /// The banner holds a secret that is still in the clipboard: a click
    /// clears it now.
    static func canClear(_ banner: ClipboardModel.Banner?, at now: Date) -> Bool {
        guard let expiresAt = banner?.copy?.expiresAt else { return false }
        return now < expiresAt
    }

    /// What a banner calls for at a given time.
    static func phase(for banner: ClipboardModel.Banner?, at now: Date) -> Phase {
        switch banner {
        case nil: .hidden
        // The clipboard takes this one back itself, after a moment.
        case .cleared: .announcing
        case .copied(let copy):
            if now < copy.copiedAt.addingTimeInterval(announcement) {
                .announcing
            } else if let expiresAt = copy.expiresAt, now < expiresAt {
                .counting
            } else {
                .hidden
            }
        }
    }

    /// When the phase of this banner changes by itself, if it does.
    static func nextChange(for banner: ClipboardModel.Banner, at now: Date) -> Date? {
        guard let copy = banner.copy else { return nil }
        let opened = copy.copiedAt.addingTimeInterval(announcement)
        return now < opened ? opened : nil
    }
}

/// The sizes of the island, in points.
enum IslandMetrics {
    /// The window: room for the widest notch, opened.
    static let canvas = CGSize(width: 440, height: 120)
    /// Each side of the notch while counting: room for one small sign.
    static let wing: CGFloat = 40
    /// Each side of the notch while announcing.
    static let openWing: CGFloat = 64
    /// The least width of the open island, so two lines of text fit.
    static let openWidth: CGFloat = 300
    /// The two lines of text under the notch.
    static let textHeight: CGFloat = 52
    /// The height of the island where no menu bar says it.
    static let barHeight: CGFloat = 28

    static func size(_ phase: IslandState.Phase, notch: CGSize) -> CGSize {
        switch phase {
        case .hidden: notch
        case .counting: CGSize(width: notch.width + 2 * wing, height: notch.height)
        case .announcing:
            CGSize(width: max(notch.width + 2 * openWing, openWidth), height: notch.height + textHeight)
        }
    }

    /// The bottom corners. The notch has round ones: the island keeps them.
    static func radius(_ phase: IslandState.Phase) -> CGFloat {
        phase == .announcing ? 16 : 9
    }
}
