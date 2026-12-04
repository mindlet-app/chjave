import AppKit
import Observation
import SwiftUI

/// The notice at the top right of the screen. The panel has closed: this
/// says what went into the clipboard, then leaves.
///
/// Always in inverse contrast: dark on a light theme, light on a dark one,
/// so it reads against any window behind it.
struct ToastView: View {
    let state: ToastState
    var dismiss: () -> Void = {}

    static let width: CGFloat = 360

    var body: some View {
        Group {
            if let banner = state.banner {
                content(banner)
            }
        }
        .frame(width: Self.width)
        .onTapGesture(perform: dismiss)
    }

    private func content(_ banner: ClipboardModel.Banner) -> some View {
        HStack(spacing: 12) {
            Rectangle()
                .fill(Color.highlight)
                .frame(width: 12, height: 12)
                .border(Color.onInverse, width: 1)
            VStack(alignment: .leading, spacing: 3) {
                SystemLabel(title(banner), color: .onInverse)
                Text(detail(banner))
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

    /// The delay is the one at the moment of the copy: the notice is gone
    /// long before it would need counting down.
    private func detail(_ banner: ClipboardModel.Banner) -> LocalizedStringResource {
        guard case .copied(let copy) = banner else { return .toastClearedDetail }
        let seconds = max(Int((copy.expiresAt?.timeIntervalSince(copy.copiedAt) ?? 0).rounded()), 0)
        return switch copy.kind {
        case .password: .toastPasswordDetail(path: copy.entryPath, seconds: seconds)
        case .otp: .toastOtpDetail(path: copy.entryPath, seconds: seconds)
        case .username: .toastPlainDetail(path: copy.entryPath, value: copy.visibleValue ?? "")
        }
    }
}

/// What the notice shows. It keeps its last content while it fades out.
@MainActor
@Observable
final class ToastState {
    var banner: ClipboardModel.Banner?
}

/// Shows the notice when something is copied, and takes it away after a
/// moment. The clipboard keeps its own, longer deadline.
@MainActor
final class ToastController {
    let panel: FloatingPanel
    private let clipboard: ClipboardModel
    private let state = ToastState()
    private var dismissal: Task<Void, Never>?
    /// Counts the appearances: a fade-out that ends after a newer notice
    /// came must not close it.
    private var appearance = 0

    /// Long enough to read two short lines, short enough to be forgotten.
    private static let visibleFor: Duration = .seconds(2.5)
    private static let margin: CGFloat = 16
    /// How far the notice slides down as it appears.
    private static let travel: CGFloat = 10

    init(clipboard: ClipboardModel) {
        self.clipboard = clipboard
        panel = FloatingPanel(content: EmptyView())
        panel.contentView = NSHostingView(
            rootView: ToastView(state: state) { [weak clipboard] in clipboard?.dismissBanner() })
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
        guard let banner = clipboard.banner, !clipboard.isShownInWindow else {
            if clipboard.banner == nil { state.banner = nil }
            hide()
            return
        }
        // The same copy is announced once: the clipboard keeps it for 45
        // seconds, the notice does not come back during that time.
        guard banner != state.banner else { return }
        state.banner = banner
        show()
        dismissal?.cancel()
        dismissal = Task { [weak self] in
            try? await Task.sleep(for: Self.visibleFor)
            guard !Task.isCancelled else { return }
            self?.hide()
        }
    }

    /// Fades in while sliding down a little, from under the menu bar.
    private func show() {
        guard let area = (NSScreen.main ?? NSScreen.screens.first)?.visibleFrame else { return }
        appearance += 1
        panel.contentView?.layoutSubtreeIfNeeded()
        let size = panel.contentView?.fittingSize ?? .zero
        let place = NSRect(
            x: area.maxX - size.width - Self.margin, y: area.maxY - size.height - Self.margin,
            width: size.width, height: size.height)
        // No movement for who asked macOS for less of it: the fade stays.
        let travel = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion ? 0 : Self.travel
        if !panel.isVisible {
            panel.alphaValue = 0
            panel.setFrame(place.offsetBy(dx: 0, dy: travel), display: true)
        }
        panel.orderFrontRegardless()
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0.18
            context.timingFunction = CAMediaTimingFunction(name: .easeOut)
            panel.animator().alphaValue = 1
            panel.animator().setFrame(place, display: true)
        }
    }

    private func hide() {
        dismissal?.cancel()
        guard panel.isVisible else { return }
        let leaving = appearance
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0.22
            context.timingFunction = CAMediaTimingFunction(name: .easeIn)
            panel.animator().alphaValue = 0
        } completionHandler: { [weak self] in
            Task { @MainActor in
                guard let self, self.appearance == leaving else { return }
                self.panel.orderOut(nil)
            }
        }
    }
}
