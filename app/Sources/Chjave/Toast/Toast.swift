import AppKit
import SwiftUI

/// The banner at the top right of the screen. The panel has closed: this
/// says what is in the clipboard and when it will be cleared.
///
/// Always in inverse contrast: dark on a light theme, light on a dark one,
/// so it reads against any window behind it.
struct ToastView: View {
    let clipboard: ClipboardModel
    @Environment(\.colorScheme) private var colorScheme

    static let width: CGFloat = 360

    var body: some View {
        // Redrawn ten times a second while visible: the bar empties smoothly.
        TimelineView(.periodic(from: .now, by: 0.1)) { timeline in
            if let banner = clipboard.banner {
                content(banner, now: timeline.date)
            }
        }
        .frame(width: Self.width)
        .onTapGesture { clipboard.dismissBanner() }
    }

    private func content(_ banner: ClipboardModel.Banner, now: Date) -> some View {
        VStack(spacing: 0) {
            HStack(spacing: 12) {
                Rectangle()
                    .fill(Color.highlight)
                    .frame(width: 12, height: 12)
                    .border(Color.onInverse, width: 1)
                VStack(alignment: .leading, spacing: 3) {
                    SystemLabel(title(banner), color: .onInverse)
                    Text(detail(banner, now: now))
                        .font(Theme.sans(13))
                        .foregroundStyle(Color.onInverseSecondary)
                        .lineLimit(1)
                        .truncationMode(.middle)
                        .monospacedDigit()
                }
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 20)
            .padding(.vertical, 14)
            ProgressBar(
                fraction: fraction(banner, now: now),
                color: colorScheme == .dark ? .onInverse : .highlight,
                track: .onInverseSecondary, height: 3)
        }
        .background(Color.inverse)
    }

    private func title(_ banner: ClipboardModel.Banner) -> LocalizedStringResource {
        switch banner {
        case .cleared: .toastClearedTitle
        case .copied(let copy):
            switch copy.kind {
            case .password: .toastPasswordTitle
            case .otp: .toastOtpTitle
            case .username: .toastUsernameTitle
            }
        }
    }

    private func detail(_ banner: ClipboardModel.Banner, now: Date) -> LocalizedStringResource {
        guard case .copied(let copy) = banner else { return .toastClearedDetail }
        let seconds = Int((copy.expiresAt?.timeIntervalSince(now) ?? 0).rounded(.up))
        return switch copy.kind {
        case .password: .toastPasswordDetail(path: copy.entryPath, seconds: max(seconds, 0))
        case .otp: .toastOtpDetail(path: copy.entryPath, seconds: max(seconds, 0))
        case .username: .toastPlainDetail(path: copy.entryPath, value: copy.visibleValue ?? "")
        }
    }

    /// How much of the bar is left: full when just copied, empty at the deadline.
    private func fraction(_ banner: ClipboardModel.Banner, now: Date) -> Double {
        guard case .copied(let copy) = banner else { return 0 }
        guard let expiresAt = copy.expiresAt else { return 1 }
        let total = expiresAt.timeIntervalSince(copy.copiedAt)
        return total > 0 ? expiresAt.timeIntervalSince(now) / total : 0
    }
}

/// Puts the banner on screen while the clipboard has something to say.
@MainActor
final class ToastController {
    let panel: FloatingPanel
    private let clipboard: ClipboardModel

    init(clipboard: ClipboardModel) {
        self.clipboard = clipboard
        panel = FloatingPanel(content: ToastView(clipboard: clipboard))
        panel.takesKeyboard = false
        panel.level = .statusBar
        observe()
    }

    /// Observation, from outside SwiftUI: run `update` each time the banner
    /// changes. The system calls `onChange` once, so we subscribe again.
    private func observe() {
        withObservationTracking {
            _ = clipboard.banner
            _ = clipboard.isShownInWindow
        } onChange: { [weak self] in
            Task { @MainActor in
                self?.update()
                self?.observe()
            }
        }
    }

    private func update() {
        // The main window, when it is in front, says it in its own footer.
        guard clipboard.banner != nil, !clipboard.isShownInWindow else {
            panel.orderOut(nil)
            return
        }
        guard let area = (NSScreen.main ?? NSScreen.screens.first)?.visibleFrame else { return }
        panel.setContentSize(panel.contentView?.fittingSize ?? .zero)
        let size = panel.frame.size
        panel.setFrameOrigin(NSPoint(x: area.maxX - size.width - 16, y: area.maxY - size.height - 16))
        panel.orderFrontRegardless()
    }
}
