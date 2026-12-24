import AppKit
import ChjaveCore

/// What the person can do with the files of an entry.
extension ManagerModel {
    /// The file the keys act on. In the filter field, they type.
    var activeFile: EntryFile? {
        guard !isFiltering, folderDetail == nil, detail.secret != nil, files.entry == detail.entry?.path else { return nil }
        return files.selected
    }

    /// The keys of the files. `⇥` goes to them, `ESC` back to the entry.
    func handleFiles(_ stroke: KeyStroke) -> Bool {
        guard let file = activeFile else {
            guard stroke == KeyStroke(key: .tab), !isFiltering, folderDetail == nil, detail.secret != nil,
                files.entry == detail.entry?.path, !files.files.isEmpty
            else { return false }
            files.moveSelection(by: 1)
            return true
        }
        switch stroke {
        case KeyStroke(key: .up): files.moveSelection(by: -1)
        case KeyStroke(key: .down): files.moveSelection(by: 1)
        case KeyStroke(key: .enter), KeyStroke(key: .character(" ")): files.open(file)
        case KeyStroke(key: .character("s"), command: true, shift: true): files.askWhere(file)
        case .command("e"): askRenameFile(file)
        case KeyStroke(key: .delete, command: true): askDeleteFile(file)
        case KeyStroke(key: .escape), KeyStroke(key: .tab): files.select(nil)
        default: return false
        }
        return true
    }

    // MARK: Adding

    /// Whether files can join the entry on screen.
    var canAddFiles: Bool {
        sheet == nil && form == nil && history == nil && folderDetail == nil && detail.secret != nil
    }

    func chooseFiles() {
        guard canAddFiles else { return }
        let panel = NSOpenPanel()
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = true
        panel.prompt = String(localized: .filesChoose)
        guard panel.runModal() == .OK else { return }
        addFiles(panel.urls)
    }

    /// Files were chosen, or dropped on the entry: their names first.
    @discardableResult
    func addFiles(_ sources: [URL]) -> Bool {
        let sources = sources.filter(\.isFileURL)
        guard canAddFiles, let entry = detail.entry, !sources.isEmpty else { return false }
        let taken = files.entry == entry.path ? files.files.map(\.name) : []
        sheet = .file(.add(AddFilesModel(path: entry.path, sources: sources, taken: taken)))
        return true
    }

    func confirmAddFiles() {
        guard case .file(.add(let add)) = sheet, add.canAdd else { return }
        add.isWorking = true
        add.failure = nil
        Task {
            defer { add.isWorking = false }
            do {
                try await vault.addFiles(add.toAdd, to: add.path)
                if case .file(.add) = sheet { sheet = nil }
                await files.load(add.path)
            } catch {
                add.failure = Failure(error)
                // Someone may have taken the name meanwhile: ask again.
                await files.load(add.path)
                add.taken = files.files.map(\.name)
            }
        }
    }

    // MARK: Renaming and deleting

    func askRenameFile(_ file: EntryFile) {
        guard canAddFiles, let path = files.entry else { return }
        let others = files.files.map(\.name).filter { $0 != file.name }
        sheet = .file(.rename(RenameFileModel(path: path, name: file.name, taken: others)))
    }

    func confirmRenameFile() {
        guard case .file(.rename(let rename)) = sheet, rename.canRename else { return }
        rename.isWorking = true
        rename.failure = nil
        Task {
            defer { rename.isWorking = false }
            do {
                try await vault.renameFile(rename.name, of: rename.path, to: rename.newName)
                if case .file(.rename) = sheet { sheet = nil }
                await files.load(rename.path)
                let name = suggestedFileName(name: rename.newName)
                if files.selection == nil, files.files.contains(where: { $0.name == name }) { files.select(name) }
            } catch {
                rename.failure = Failure(error)
            }
        }
    }

    func askDeleteFile(_ file: EntryFile) {
        guard canAddFiles, let path = files.entry else { return }
        sheet = .file(.delete(DeleteFileModel(path: path, name: file.name)))
    }

    func confirmDeleteFile() {
        guard case .file(.delete(let delete)) = sheet, !delete.isWorking else { return }
        delete.isWorking = true
        delete.failure = nil
        Task {
            defer { delete.isWorking = false }
            do {
                // The line below takes the place of the one that goes.
                let names = files.files.map(\.name)
                let index = names.firstIndex(of: delete.name) ?? 0
                let next = names.indices.contains(index + 1) ? names[index + 1] : names[..<index].last
                try await vault.removeFile(delete.name, of: delete.path)
                if case .file(.delete) = sheet { sheet = nil }
                await files.load(delete.path)
                if files.entry == delete.path { files.select(next) }
            } catch {
                delete.failure = Failure(error)
            }
        }
    }

    /// From the journal: puts back the file a line says was deleted, and
    /// shows it with its entry.
    func undeleteFile(_ name: String, of path: String) {
        guard !journal.isRestoring else { return }
        Task {
            guard await journal.undeleteFile(name, of: path) else { return }
            section = .all
            select(path)
            await files.load(path)
            files.select(name)
        }
    }

    /// `⌘⌫` deletes, as for an entry; `↵` does not.
    func handleFileSheet(_ stroke: KeyStroke, _ file: FileSheet) -> Bool {
        switch (stroke, file) {
        case (KeyStroke(key: .escape), _): if !file.isWorking { closeSheet() }
        case (KeyStroke(key: .enter), .add), (KeyStroke(key: .enter, command: true), .add): confirmAddFiles()
        case (KeyStroke(key: .enter), .rename), (KeyStroke(key: .enter, command: true), .rename): confirmRenameFile()
        case (KeyStroke(key: .enter), .delete): break
        case (KeyStroke(key: .delete, command: true), .delete): confirmDeleteFile()
        default: return false
        }
        return true
    }
}

/// What a sheet about files asks.
enum FileSheet {
    case add(AddFilesModel)
    case rename(RenameFileModel)
    case delete(DeleteFileModel)

    @MainActor var isWorking: Bool {
        switch self {
        case .add(let add): add.isWorking
        case .rename(let rename): rename.isWorking
        case .delete(let delete): delete.isWorking
        }
    }
}
