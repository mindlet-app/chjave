import AppKit
import Observation
import SwiftUI

/// Shows the island when something is copied, shrinks it while the clipboard
/// holds a secret, and takes it away when the clipboard is cleared. It also
/// gives it, for a moment, to the sync and the lock when they have news.
@MainActor
final class IslandController {
    let panel: NSPanel
    let state: IslandState
    private let clipboard: ClipboardModel
    private let vault: VaultModel
    private let lock: LockModel
    /// Opens the sync section of the main window.
    private let openSync: () -> Void
    private var nextStep: Task<Void, Never>?
    private var noticeEnd: Task<Void, Never>?
    /// Counts the appearances: a closing that ends after the island came
    /// back must not take it off the screen.
    private var appearance = 0
    /// The last banner said aloud. A copy is announced once.
    private var announced: ClipboardModel.Banner?
    /// What the sync and the lock last said, to speak only of a change.
    private var lastActivity: SyncActivity = .idle
    private var lastNews: SyncNews?
    private var wasLocked = false
    private var pointerMonitors: [Any] = []
    /// For tests on a screen with a notch: act as if it had none.
    var ignoresNotch = false

    /// Longer than the closing animation.
    private static let closing: Duration = .milliseconds(500)

    init(services: Services, openSync: @escaping () -> Void) {
        clipboard = services.clipboard
        vault = services.vault
        lock = services.lock
        self.openSync = openSync
        let state = IslandState()
        self.state = state
        let island = IslandPanel(size: IslandMetrics.canvas)
        panel = island
        lastNews = vault.news
        wasLocked = lock.isLocked
        island.contentView = FirstClickHostingView(rootView: IslandView(state: state) { [weak self] in self?.clicked() })
        observe()
        observeNews()
    }

    // MARK: What to show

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
        var phase = IslandState.phase(for: banner, at: now)
        // A new copy is more urgent than a notice: it takes its place.
        if state.notice != nil, let banner, phase == .announcing, banner != announced { endNotice() }
        if state.notice != nil {
            show(.announcing)
            followThePointer()
            return
        }
        guard let banner, phase != .hidden else {
            hide()
            return
        }
        if state.isHovered, IslandState.canClear(banner, at: now) { phase = .announcing }
        state.banner = banner
        // Opened under the pointer, it was announced already.
        if phase == .announcing, banner != announced {
            announced = banner
            say(String(localized: banner.title) + ". " + String(localized: banner.detail(at: now)))
        }
        show(phase)
        followThePointer()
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
        state.isHovered = false
        panel.ignoresMouseEvents = true
        watchThePointer(false)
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

    /// VoiceOver cannot see the island open: it is told what it says.
    private func say(_ words: String) {
        NSAccessibility.post(
            element: NSApplication.shared, notification: .announcementRequested,
            userInfo: [.announcement: words, .priority: NSAccessibilityPriorityLevel.high.rawValue])
    }

    // MARK: News from the sync and the lock

    private func observeNews() {
        withObservationTracking {
            _ = vault.syncActivity
            _ = vault.news
            _ = lock.isLocked
        } onChange: { [weak self] in
            Task { @MainActor in
                self?.newsChanged()
                self?.observeNews()
            }
        }
    }

    private func newsChanged() {
        let activity = vault.syncActivity
        if activity != lastActivity, let notice = Self.notice(for: activity, waiting: Int(vault.syncStatus?.ahead ?? 0)) {
            announce(notice)
        }
        if activity != .syncing { lastActivity = activity }
        if let news = vault.news, news != lastNews {
            announce(.init(title: String(localized: .islandSyncedTitle), detail: String(localized: .islandSyncedDetail(count: news.received)), action: .openSync))
        }
        lastNews = vault.news
        if lock.isLocked, !wasLocked {
            announce(.init(title: String(localized: .islandLockedTitle), detail: String(localized: .islandLockedDetail)))
        }
        wasLocked = lock.isLocked
    }

    /// What a new sync state has to say, if anything. Going offline matters
    /// only when changes wait to be sent.
    static func notice(for activity: SyncActivity, waiting: Int) -> IslandState.Notice? {
        switch activity {
        case .idle, .syncing: nil
        case .offline:
            waiting > 0
                ? .init(title: String(localized: .islandOfflineTitle), detail: String(localized: .islandOfflineDetail(count: waiting)), tone: .warning)
                : nil
        case .conflict:
            .init(title: String(localized: .islandConflictTitle), detail: String(localized: .islandConflictDetail), tone: .warning, action: .openSync)
        case .failed(let failure):
            .init(title: String(localized: .islandFailedTitle), detail: String(localized: failure.title), tone: .warning, action: .openSync)
        }
    }

    /// Gives the island to a notice for a moment. Not while Chjave is in
    /// front: its windows say it already.
    func announce(_ notice: IslandState.Notice, evenInFront: Bool = false) {
        guard evenInFront || !NSApplication.shared.isActive else { return }
        noticeEnd?.cancel()
        state.notice = notice
        say(notice.title + ". " + notice.detail)
        update()
        noticeEnd = Task { [weak self] in
            try? await Task.sleep(for: .seconds(IslandState.noticeTime))
            // Under the pointer, it waits to be read or clicked.
            while let self, !Task.isCancelled, self.state.isHovered {
                try? await Task.sleep(for: .milliseconds(500))
            }
            guard !Task.isCancelled else { return }
            self?.endNotice()
            self?.update()
        }
    }

    private func endNotice() {
        noticeEnd?.cancel()
        state.notice = nil
    }

    // MARK: The pointer

    /// The window lets every click through, except on the island when a
    /// click there does something. Moving the pointer is watched to know, and
    /// only then: watched all day, every move on this Mac would wake Chjave.
    private func watchThePointer(_ isWatching: Bool) {
        guard isWatching == pointerMonitors.isEmpty else { return }
        guard isWatching else {
            pointerMonitors.forEach(NSEvent.removeMonitor)
            pointerMonitors = []
            return
        }
        let moves: NSEvent.EventTypeMask = [.mouseMoved, .leftMouseDragged]
        if let global = NSEvent.addGlobalMonitorForEvents(matching: moves, handler: { [weak self] _ in
            MainActor.assumeIsolated { self?.followThePointer() }
        }) {
            pointerMonitors.append(global)
        }
        if let local = NSEvent.addLocalMonitorForEvents(matching: moves, handler: { [weak self] event in
            MainActor.assumeIsolated { self?.followThePointer() }
            return event
        }) {
            pointerMonitors.append(local)
        }
    }

    /// True when a click on the island would do something now.
    private var isClickable: Bool {
        if let notice = state.notice { return notice.action != .none }
        return !clipboard.isShownInWindow && IslandState.canClear(clipboard.banner, at: .now)
    }

    private func followThePointer() {
        let canBeClicked = panel.isVisible && isClickable
        watchThePointer(canBeClicked)
        // About to open, or closing: not under the pointer yet.
        guard canBeClicked, state.phase != .hidden || state.isHovered else { return setHovered(false) }
        let size = IslandMetrics.size(state.phase, notch: state.notch)
        let island = NSRect(
            x: panel.frame.midX - size.width / 2, y: panel.frame.maxY - size.height, width: size.width, height: size.height)
        setHovered(island.contains(NSEvent.mouseLocation))
    }

    private func setHovered(_ hovered: Bool) {
        // Asked only for a change: it is a message to the window server.
        if panel.ignoresMouseEvents == hovered { panel.ignoresMouseEvents = !hovered }
        guard hovered != state.isHovered else { return }
        state.isHovered = hovered
        // Open under the pointer, back to its signs when it leaves.
        if state.notice == nil { update() }
    }

    func clicked() {
        if let notice = state.notice {
            guard notice.action == .openSync else { return }
            endNotice()
            setHovered(false)
            update()
            openSync()
        } else if IslandState.canClear(clipboard.banner, at: .now) {
            setHovered(false)
            clipboard.clearIfOurs()
        }
    }
}

/// A click on the island acts at once: no first click to bring a window to
/// the front, since this one never comes there.
private final class FirstClickHostingView<Content: View>: NSHostingView<Content> {
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
}

/// The window of the island. It lies over the menu bar, lets clicks through
/// unless they are for the island, and never takes the keyboard.
private final class IslandPanel: NSPanel {
    init(size: CGSize) {
        super.init(
            contentRect: NSRect(origin: .zero, size: size), styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered, defer: true)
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
