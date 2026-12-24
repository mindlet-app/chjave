import AppKit
import ChjaveCore
import Observation

/// The files of the entry in the detail column, and the one the keys act
/// on. Nothing is decrypted to list them.
@MainActor
@Observable
final class FilesModel {
    /// The entry they belong to.
    private(set) var entry: String?
    private(set) var files: [EntryFile] = []
    /// The name of the file the keys act on. Nil while they act on the entry.
    private(set) var selection: String?
    /// True while a file is decrypted.
    private(set) var isWorking = false
    private(set) var failure: Failure?
    /// Where a file was just written in clear, for the person to know.
    private(set) var saved: URL?

    /// True while files are held over the entry.
    var isTargeted = false

    /// The file in clear that Quick Look shows. Erased as soon as it closes.
    private(set) var preview: URL? {
        didSet {
            if let oldValue, oldValue != preview { PreviewFolder.erase(oldValue) }
        }
    }

    @ObservationIgnored let previewer = FilePreviewer()

    private let vault: VaultModel
    private let unlock: @MainActor () async -> Bool
    /// Goes up when what was asked no longer matters: locked, or closed.
    private var generation = 0

    init(vault: VaultModel, unlock: @escaping @MainActor () async -> Bool) {
        self.vault = vault
        self.unlock = unlock
        previewer.closed = { [weak self] in self?.preview = nil }
    }

    var selected: EntryFile? { files.first { $0.name == selection } }

    /// Reads the files of `path`, and keeps the selection if it is still there.
    func load(_ path: String) async {
        if path != entry { clear(for: path) }
        do {
            let files = try await vault.files(of: path)
            guard path == entry, !Task.isCancelled else { return }
            self.files = files
            if selected == nil { selection = nil }
        } catch {
            guard path == entry, !Task.isCancelled else { return }
            files = []
            failure = Failure(error)
        }
    }

    func select(_ name: String?) {
        selection = name
        failure = nil
        saved = nil
    }

    func moveSelection(by offset: Int) {
        guard !files.isEmpty else { return }
        let current = files.firstIndex { $0.name == selection } ?? (offset > 0 ? -1 : files.count)
        select(files[min(max(current + offset, 0), files.count - 1)].name)
    }

    /// Forgets the files, and erases what was in clear for a preview.
    func forget() {
        clear(for: nil)
        PreviewFolder.eraseAll()
    }

    func closePreview() {
        generation += 1
        guard preview != nil else { return }
        previewer.close()
        preview = nil
    }

    private func clear(for path: String?) {
        closePreview()
        entry = path
        files = []
        selection = nil
        failure = nil
        saved = nil
    }

    // MARK: In clear

    /// Shows a file with Quick Look.
    func open(_ file: EntryFile) {
        write { path in
            let place = try PreviewFolder.place(for: file.name)
            do {
                let generation = self.generation
                try await self.vault.saveFile(file.name, of: path, to: place, overwrite: false)
                // Locked while it was being decrypted: nobody looks any more.
                guard generation == self.generation else { return PreviewFolder.erase(place) }
                self.preview = place
                self.previewer.show(place)
            } catch {
                PreviewFolder.erase(place)
                throw error
            }
        }
    }

    /// Asks where to write a file in clear.
    func askWhere(_ file: EntryFile) {
        guard !isWorking else { return }
        let panel = NSSavePanel()
        panel.nameFieldStringValue = suggestedFileName(name: file.name)
        panel.message = String(localized: .filesSaveMessage)
        // iCloud may copy the Desktop and the Documents: not offered first.
        panel.directoryURL = .downloadsDirectory
        guard panel.runModal() == .OK, let place = panel.url else { return }
        save(file, to: place)
    }

    /// The panel already asked before it takes the place of another file.
    func save(_ file: EntryFile, to place: URL) {
        write { path in
            try await self.vault.saveFile(file.name, of: path, to: place, overwrite: true)
            self.saved = place
        }
    }

    private func write(_ work: @escaping @MainActor (String) async throws -> Void) {
        guard let path = entry, !isWorking else { return }
        isWorking = true
        failure = nil
        saved = nil
        Task {
            defer { isWorking = false }
            guard await unlock() else { return }
            do {
                try await work(path)
            } catch {
                if path == entry { failure = Failure(error) }
            }
        }
    }
}
