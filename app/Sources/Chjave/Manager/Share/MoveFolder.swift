import ChjaveCore
import Observation
import SwiftUI

/// Moving a folder, or giving it another name: "clients" becomes
/// "mindlet/clients", with all it holds.
@MainActor
@Observable
final class MoveFolderModel {
    let folder: String
    /// Where it goes: the full path of the folder, as typed.
    var target: String
    private(set) var completionCount = 0
    var failure: Failure?
    var isWorking = false

    private let vault: VaultModel
    /// Every folder of the store, those above another included.
    private let folders: [String]

    init(folder: String, vault: VaultModel) {
        self.folder = folder
        self.vault = vault
        target = folder
        folders = Set(vault.entries.flatMap { FolderTree.lineage(of: $0.folder) })
            .sorted { $0.localizedStandardCompare($1) == .orderedAscending }
    }

    var name: String { FolderTree.name(of: folder) }
    var entryCount: Int { vault.entries.count { FolderTree.contains(folder, $0.folder) } }

    var trimmedTarget: String {
        target.trimmingCharacters(in: CharacterSet(charactersIn: "/ "))
    }

    /// The folders it can go in, for what is typed: "min" offers
    /// "mindlet/clients" when "clients" moves.
    var completions: [String] {
        let typed = target.trimmingCharacters(in: .whitespaces)
        guard typed != folder, !typed.isEmpty else { return [] }
        let places = folders.filter { !FolderTree.contains(folder, $0) }
        // What is typed is already such a place: nothing left to offer.
        if places.contains(where: { $0 + "/" + name == typed }) { return [] }
        return searchFolders(places, typed).prefix(3).map { $0 + "/" + name }
    }

    private func searchFolders(_ places: [String], _ typed: String) -> [String] {
        let query = typed.lowercased().trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        return places.filter { $0.lowercased().hasPrefix(query) }
            + places.filter { !$0.lowercased().hasPrefix(query) && $0.lowercased().contains(query) }
    }

    func complete(with path: String) {
        target = path
        completionCount += 1
    }

    enum Problem {
        case insideItself, invalid
    }

    var problem: Problem? {
        let path = trimmedTarget
        if path != folder, FolderTree.contains(folder, path) { return .insideItself }
        let isValid = path.split(separator: "/", omittingEmptySubsequences: false)
            .allSatisfy { !$0.isEmpty && !$0.hasPrefix(".") && $0 == $0.trimmingCharacters(in: .whitespaces) }
        return path.isEmpty || isValid ? nil : .invalid
    }

    var canMove: Bool { !isWorking && !trimmedTarget.isEmpty && trimmedTarget != folder && problem == nil }

    /// The readers change with the place: their number before and after.
    /// Nil when they stay the same, or when the folder has its own list.
    var newReaders: Int? {
        let decider = vault.listFolder(of: folder)
        guard canMove, decider != folder else { return nil }
        let newDecider = vault.listFolder(of: trimmedTarget)
        return newDecider == decider ? nil : vault.keyCount(of: trimmedTarget)
    }

    /// The new place is already a folder: the entries join it.
    var joins: Bool { canMove && folders.contains(trimmedTarget) }
}

extension ManagerModel {
    /// `⌘E` on a folder: where it goes, or its new name.
    func openMoveFolder() {
        guard canShare, let folder = folderDetail?.folder else { return }
        sheet = .moveFolder(MoveFolderModel(folder: folder, vault: vault))
    }

    func confirmMoveFolder() {
        guard case .moveFolder(let move) = sheet, move.canMove else { return }
        move.isWorking = true
        move.failure = nil
        Task {
            defer { move.isWorking = false }
            // Entries whose readers change are decrypted, then encrypted again.
            if move.newReaders != nil { guard await services.lock.ensureUnlocked() else { return } }
            do {
                let target = move.trimmedTarget
                let wasOpen = openFolders.contains(move.folder)
                _ = try await vault.moveFolder(move.folder, to: target)
                if case .moveFolder = sheet { sheet = nil }
                section = .folder(target)
                if wasOpen { setFolder(target, open: true) }
                await journal.refresh()
            } catch {
                move.failure = Failure(error)
            }
        }
    }
}

struct MoveFolderSheet: View {
    let model: ManagerModel
    @Bindable var move: MoveFolderModel
    @FocusState private var focus: Bool?
    @State private var caret: TextSelection?

    var body: some View {
        SheetFrame(kicker: .shareKickerFolder, title: Text(.folderMoveTitle(folder: move.folder)), width: 600) {
            VStack(alignment: .leading, spacing: 8) {
                Field(
                    .folderMoveName, text: $move.target, mono: true, error: error, selection: $caret, id: true,
                    focus: $focus)
                let completions = move.completions
                if !completions.isEmpty {
                    HStack(spacing: 6) {
                        KeyCap(key: "⇥", color: .secondaryInk)
                        ForEach(completions, id: \.self) { path in
                            Button {
                                move.complete(with: path)
                            } label: {
                                Text(verbatim: path)
                                    .font(Theme.mono(12))
                                    .lineLimit(1)
                                    .foregroundStyle(path == completions[0] ? Color.onInverse : Color.ink)
                                    .padding(.horizontal, 6)
                                    .padding(.vertical, 3)
                                    .background(path == completions[0] ? Color.inverse : Color.clear)
                                    .border(Color.ink, width: 1)
                                    .contentShape(Rectangle())
                            }
                            .buttonStyle(PressedStyle())
                        }
                        Spacer(minLength: 0)
                    }
                }
                Text(.folderMoveHelp)
                    .font(Theme.sans(12))
                    .foregroundStyle(Color.secondaryInk)
                    .lineSpacing(2)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if let readers = move.newReaders {
                Banner(text: Text(.folderMoveReaders(count: readers)), kind: .warning)
            } else if move.joins {
                Banner(text: Text(.folderMoveJoins(folder: move.trimmedTarget)), kind: .info)
            }
            if let failure = move.failure { Banner(failure) }
        } info: {
            Text(.folderMoveCount(count: move.entryCount)).font(Theme.sans(12)).foregroundStyle(Color.secondaryInk)
        } buttons: {
            ActionButton(title: .editCancel, kind: .secondary, key: "ESC") { model.closeSheet() }
            ActionButton(title: .folderMove, key: "↵") { model.confirmMoveFolder() }.disabled(!move.canMove)
        }
        .onAppear(perform: focusName)
        .onChange(of: move.completionCount) { focusName() }
    }

    private var error: LocalizedStringResource? {
        switch move.problem {
        case .insideItself: .folderMoveInside
        case .invalid: .editPathInvalid
        case nil: nil
        }
    }

    private func focusName() {
        focus = true
        Task {
            caret = TextSelection(insertionPoint: move.target.endIndex)
            try? await Task.sleep(for: .milliseconds(60))
            caret = nil
            caret = TextSelection(insertionPoint: move.target.endIndex)
        }
    }
}
