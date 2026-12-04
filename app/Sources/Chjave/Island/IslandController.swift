import AppKit
import Observation
import SwiftUI

/// Shows the island when something is copied, shrinks it while the clipboard
/// holds a secret, and takes it away when the clipboard is cleared.
@MainActor
final class IslandController {
    let panel: NSPanel
    let state: IslandState
    private let clipboard: ClipboardModel
    private var nextStep: Task<Void, Never>?
    /// Counts the appearances: a closing that ends after the island came
    /// back must not take it off the screen.
    private var appearance = 0
    /// The last banner said aloud. A copy is announced once.
    private var announced: ClipboardModel.Banner?
    /// For tests on a screen with a notch: act as if it had none.
    var ignoresNotch = false

    /// Longer than the closing animation.
    private static let closing: Duration = .milliseconds(500)

    init(clipboard: ClipboardModel) {
        self.clipboard = clipboard
        let state = IslandState()
        self.state = state
        panel = IslandPanel(content: IslandView(state: state), size: IslandMetrics.canvas)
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
        nextStep?.cancel()
        if clipboard.banner == nil { announced = nil }
        // The main window, when it is in front, says it in its own footer.
        let banner = clipboard.isShownInWindow ? nil : clipboard.banner
        let now = Date.now
        let phase = IslandState.phase(for: banner, at: now)
        guard let banner, phase != .hidden else {
            hide()
            return
        }
        state.banner = banner
        if phase == .announcing, banner != announced {
            announced = banner
            say(banner, at: now)
        }
        show(phase)
        if let change = IslandState.nextChange(for: banner, at: now) {
            nextStep = Task { [weak self] in
                try? await Task.sleep(for: .seconds(change.timeIntervalSince(now)))
                guard !Task.isCancelled else { return }
                self?.update()
            }
        }
    }

    private func show(_ phase: IslandState.Phase) {
        appearance += 1
        guard !panel.isVisible else {
            state.phase = phase
            return
        }
        guard let screen = NSScreen.main ?? NSScreen.screens.first else { return }
        place(on: screen)
        state.phase = .hidden
        panel.orderFrontRegardless()
        // The closed island is drawn once before it opens: it grows out of
        // the notch instead of appearing open.
        DispatchQueue.main.async { [state] in state.phase = phase }
    }

    private func hide() {
        state.phase = .hidden
        guard panel.isVisible else { return }
        appearance += 1
        let leaving = appearance
        Task { [weak self] in
            try? await Task.sleep(for: Self.closing)
            guard let self, self.appearance == leaving else { return }
            self.panel.orderOut(nil)
            self.state.banner = nil
        }
    }

    /// Puts the window at the top centre of the screen, over the menu bar,
    /// and tells the view which notch it grows from.
    private func place(on screen: NSScreen) {
        let notch = ignoresNotch ? nil : screen.notchSize
        let menuBar = screen.frame.maxY - screen.visibleFrame.maxY
        state.hasNotch = notch != nil
        state.notch = notch ?? CGSize(width: 0, height: menuBar > 0 ? menuBar : IslandMetrics.barHeight)
        let size = IslandMetrics.canvas
        panel.setFrame(
            NSRect(x: screen.frame.midX - size.width / 2, y: screen.frame.maxY - size.height, width: size.width, height: size.height),
            display: true)
    }

    /// VoiceOver cannot see the island open: it is told what was copied.
    private func say(_ banner: ClipboardModel.Banner, at now: Date) {
        let words = String(localized: banner.title) + ". " + String(localized: banner.detail(at: now))
        NSAccessibility.post(
            element: NSApplication.shared, notification: .announcementRequested,
            userInfo: [.announcement: words, .priority: NSAccessibilityPriorityLevel.high.rawValue])
    }
}

/// The window of the island. It lies over the menu bar, lets every click
/// through and never takes the keyboard.
private final class IslandPanel: NSPanel {
    init(content: some View, size: CGSize) {
        super.init(
            contentRect: NSRect(origin: .zero, size: size), styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered, defer: true)
        contentView = NSHostingView(rootView: content)
        // Just above the menu bar and its icons, under the menus they open.
        level = NSWindow.Level(rawValue: NSWindow.Level.mainMenu.rawValue + 2)
        // On every desktop, above an app in full screen, and left alone by
        // Mission Control and by the window cycle.
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        isOpaque = false
        backgroundColor = .clear
        hasShadow = false
        ignoresMouseEvents = true
        animationBehavior = .none
        isReleasedWhenClosed = false
        // See `IslandView`: black in both themes, so light colours on it.
        appearance = NSAppearance(named: .aqua)
    }

    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }

    /// macOS keeps windows under the menu bar. This one belongs over it.
    override func constrainFrameRect(_ frameRect: NSRect, to screen: NSScreen?) -> NSRect { frameRect }
}
