import ChjaveCore
import Observation
import SwiftUI

/// What each line of the menu does. Given by the app delegate.
struct MenuActions {
    var search: () -> Void = {}
    var newEntry: () -> Void = {}
    var openApp: () -> Void = {}
    var copyPassword: (Entry) -> Void = { _ in }
    var openEntry: (Entry) -> Void = { _ in }
    var sync: () -> Void = {}
    var lock: () -> Void = {}
    var settings: () -> Void = {}
    var quit: () -> Void = {}
}

/// A line of the menu that does something.
enum MenuLine: Hashable {
    case search, newEntry, openApp
    /// An entry, by its path: a click copies its password.
    case entry(String)
    case sync, lock, settings, quit

    /// The letter that runs the line with `⌘`. `⌘S` is a key of every
    /// floating window (`PanelKey`), and the entries take the digits.
    static let letters: [String: MenuLine] = ["n": .newEntry, "o": .openApp, "l": .lock, ",": .settings, "q": .quit]
}

/// What the menu lists, and which of its lines is selected.
@MainActor
@Observable
final class MenuModel {
    private(set) var favorites: [Entry] = []
    private(set) var recents: [Entry] = []
    /// The line under the pointer, or the one the arrows reached. Nil when
    /// the pointer is on none: a title, the edge, outside.
    private(set) var selection: MenuLine?

    /// How many favorites the screen has room for: see `QuickEntries`.
    @ObservationIgnored var favoriteLimit = 5
    @ObservationIgnored var actions = MenuActions()
    @ObservationIgnored var close: () -> Void = {}
    /// Where each line is drawn, to know the one under the pointer.
    @ObservationIgnored private var frames: [MenuLine: CGRect] = [:]

    /// In the order of their lines, which is the order of `⌘1`, `⌘2`…
    var entries: [Entry] { favorites + recents }

    /// Every line, from top to bottom: the path of the arrows.
    private var lines: [MenuLine] {
        [.search, .newEntry, .openApp] + entries.map { .entry($0.path) } + [.sync, .lock, .settings, .quit]
    }

    /// Takes the entries to list from those of the store.
    func list(_ all: [Entry]) {
        let quick = QuickEntries(all, favoriteLimit: favoriteLimit)
        favorites = quick.favorites
        recents = quick.recents
    }

    // MARK: Selecting

    func select(_ line: MenuLine?) {
        // Moves of the pointer inside one line change nothing.
        if line != selection { selection = line }
    }

    func place(_ line: MenuLine, at frame: CGRect) { frames[line] = frame }

    /// Follows the pointer. Nil once it left the menu.
    func point(at pointer: CGPoint?) {
        select(pointer.flatMap { pointer in lines.first { frames[$0]?.contains(pointer) == true } })
    }

    /// `↓` and `↑`: from the selected line, else from the top or the bottom.
    func move(by offset: Int) {
        let lines = lines
        let from = selection.flatMap(lines.firstIndex) ?? (offset > 0 ? -1 : lines.count)
        select(lines[min(max(from + offset, 0), lines.count - 1)])
    }

    // MARK: Running

    /// Closes the menu, then runs `action`.
    func run(_ action: () -> Void) {
        close()
        action()
    }

    func run(_ line: MenuLine) {
        switch line {
        case .search: run(actions.search)
        case .newEntry: run(actions.newEntry)
        case .openApp: run(actions.openApp)
        case .entry(let path): if let entry = entries.first(where: { $0.path == path }) { run { actions.copyPassword(entry) } }
        case .sync: run(actions.sync)
        case .lock: run(actions.lock)
        case .settings: run(actions.settings)
        case .quit: run(actions.quit)
        }
    }

    /// Runs the line that carries `⌘` plus `character`. False if none does.
    func runShortcut(_ character: String) -> Bool {
        if let line = MenuLine.letters[character] {
            run(line)
        } else if let digit = Int(character), entries.indices.contains(digit - 1) {
            run(.entry(entries[digit - 1].path))
        } else {
            return false
        }
        return true
    }
}

/// The menu under the menu bar icon: the sync state, the three main
/// actions, the favorites and the last entries used, each one click away.
///
/// The view itself never reads the selection: only the lines do, so moving
/// the pointer draws two lines again, not the menu.
struct MenuView: View {
    let model: MenuModel
    let vault: VaultModel
    let lock: LockModel
    let hotKey: HotKeyModel
    let updates: UpdateModel
    let expiry: ExpiryModel

    private static let width: CGFloat = 320
    /// The space the lines and the pointer are placed in.
    fileprivate nonisolated static let space = "menu"

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                Mark()
                Text(verbatim: "Chjave").font(Theme.sans(13, weight: .semibold)).foregroundStyle(Color.ink)
                Spacer()
                SyncIndicator(badge: vault.syncBadge, isLocked: lock.isLocked)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
            .background(Color.surface)
            Rule(strong: true)
            notes

            // The global shortcut, as chosen in the settings. Not printed when macOS did not grant it.
            row(.search, .menuSearch, key: hotKey.isFree ? hotKey.current.label : "", icon: .Icons.search)
            row(.newEntry, .menuNew, key: "⌘N", icon: .Icons.plus)
            row(.openApp, .menuOpen, key: "⌘O", icon: .Icons.ext)

            entries(.favoritesTitle, model.favorites, from: 1)
            entries(.menuRecents, model.recents, from: model.favorites.count + 1)

            Rule()
            row(.sync, .menuSync, subtitle: lastSync, key: "⌘S", icon: .Icons.sync)
            row(.lock, .menuLock, key: "⌘L", icon: .Icons.lock)
            Rule()
            row(.settings, .menuSettings, key: "⌘,", icon: .Icons.sliders)
            row(.quit, .menuQuit, key: "⌘Q")
        }
        .frame(width: Self.width)
        .background(Color.paper)
        .border(Color.ink, width: 1)
        .coordinateSpace(.named(Self.space))
        // One place follows the pointer. A line that watched for itself would
        // stay lit when macOS skips the moment the pointer leaves it.
        .onContinuousHover(coordinateSpace: .named(Self.space)) { phase in
            switch phase {
            case .active(let pointer): model.point(at: pointer)
            case .ended: model.point(at: nil)
            }
        }
    }

    /// What asks for something, above everything: a new version, then the
    /// keys to renew.
    @ViewBuilder
    private var notes: some View {
        switch updates.state {
        case .idle: EmptyView()
        case .available(let version): note(NoteStrip(text: Text(.menuUpdateAvailable(version: version)), action: .menuUpdateShow, run: act))
        case .ready(let version): note(NoteStrip(text: Text(.menuUpdateReady(version: version)), action: .menuUpdateRestart, run: act))
        }
        // The first key to renew: the others follow it in the window.
        if let summary = expiry.summary, let first = expiry.due.first, let when = first.expiry {
            note(
                NoteStrip(
                    text: Text(summary), detail: Text(verbatim: first.name + " · ") + Text(when.words), icon: .Icons.clock,
                    edge: when.daysLeft < 0 ? .danger : .warning, action: .menuExpiryShow
                ) {
                    model.run { model.actions.openEntry(first) }
                })
        }
    }

    @ViewBuilder
    private func note(_ strip: NoteStrip) -> some View {
        strip
        Rule()
    }

    private func act() { model.run(updates.act) }

    /// The favorites, or the recent ones: a title, then a line for each.
    /// `first` is the digit of the first one.
    @ViewBuilder
    private func entries(_ title: LocalizedStringResource, _ entries: [Entry], from first: Int) -> some View {
        if !entries.isEmpty {
            Rule()
            HStack {
                SystemLabel(title)
                Spacer()
            }
            .padding(.horizontal, 14)
            .padding(.top, 8)
            .padding(.bottom, 2)
            ForEach(Array(entries.enumerated()), id: \.element.path) { offset, entry in
                MenuRow(
                    line: .entry(entry.path), title: Text(verbatim: entry.name),
                    subtitle: entry.folder.isEmpty ? nil : Text(verbatim: entry.folder), key: "⌘\(first + offset)", icon: nil,
                    model: model)
            }
        }
    }

    private func row(
        _ line: MenuLine, _ title: LocalizedStringResource, subtitle: Text? = nil, key: String, icon: ImageResource? = nil
    ) -> some View {
        MenuRow(line: line, title: Text(title), subtitle: subtitle, key: key, icon: icon, model: model)
    }

    /// "up to date 2 min ago", once a sync has happened.
    private var lastSync: Text? {
        guard let lastSync = vault.syncStatus?.lastSync, vault.syncStatus?.upstream != nil else { return nil }
        return Text(.menuSyncLast(when: Formats.ago(lastSync)))
    }
}

/// "Version 0.2.0 ready · Restart", "2 keys expire soon · Show": a note with
/// a thick edge, as a banner is drawn. Not a line of the menu: the accent
/// there means "selected", and the keyboard's path through the menu stays
/// the same every day.
private struct NoteStrip: View {
    let text: Text
    var detail: Text?
    var icon: ImageResource = .Icons.importFile
    var edge: Color = .highlight
    let action: LocalizedStringResource
    let run: () -> Void
    @State private var isHovered = false

    var body: some View {
        Button(action: run) {
            HStack(spacing: 10) {
                Icon(icon)
                VStack(alignment: .leading, spacing: 2) {
                    text.font(Theme.sans(13, weight: .medium))
                    if let detail {
                        detail.font(Theme.sans(12)).foregroundStyle(Color.secondaryInk).lineLimit(1).truncationMode(.middle)
                    }
                }
                Spacer()
                Text(action)
                    .font(Theme.mono(10.5, weight: .medium))
                    .textCase(.uppercase)
                    .kerning(0.84)
                    .padding(.horizontal, 6)
                    .padding(.vertical, 3)
                    .foregroundStyle(isHovered ? Color.onHighlight : Color.ink)
                    .background(isHovered ? Color.highlight : Color.clear)
                    .border(Color.ink, width: 1)
            }
            .foregroundStyle(Color.ink)
            .padding(.leading, 14)
            .padding(.trailing, 14)
            .padding(.vertical, 9)
            .background(Color.surface)
            .overlay(alignment: .leading) { Rectangle().fill(edge).frame(width: 4) }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { isHovered = $0 }
    }
}

/// One line of the menu: an icon, a title, an optional second line, a key.
private struct MenuRow: View {
    let line: MenuLine
    let title: Text
    let subtitle: Text?
    let key: String
    let icon: ImageResource?
    let model: MenuModel

    var body: some View {
        let isSelected = model.selection == line
        Button {
            model.run(line)
        } label: {
            HStack(spacing: 10) {
                if let icon {
                    Icon(icon)
                }
                VStack(alignment: .leading, spacing: 1) {
                    title.font(Theme.sans(13, weight: .medium))
                    if let subtitle {
                        subtitle
                            .font(Theme.mono(10.5))
                            .textCase(.uppercase)
                            .kerning(0.84)
                            .foregroundStyle(isSelected ? Color.onHighlight : Color.secondaryInk)
                    }
                }
                Spacer()
                SystemLabel(verbatim: key, color: isSelected ? .onHighlight : .secondaryInk)
            }
            .foregroundStyle(isSelected ? Color.onHighlight : Color.ink)
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .background(isSelected ? Color.highlight : Color.clear)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(MenuView.space)) } action: { model.place(line, at: $0) }
    }
}
