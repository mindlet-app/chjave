import AppKit
import ChjaveCore
import ChjaveKit
import UniformTypeIdentifiers

/// What the import sheet keeps after the import: the result, and what
/// became of the file in clear.
@MainActor
@Observable
final class ImportDone {
    let result: ImportResult
    private(set) var isDeleted = false
    private(set) var deleteFailure: String?

    init(result: ImportResult) {
        self.result = result
    }

    /// Erased, not moved to the Trash: in the Trash it would still be
    /// readable.
    func deleteFile() {
        guard !isDeleted else { return }
        do {
            try FileManager.default.removeItem(at: result.file)
            isDeleted = true
            deleteFailure = nil
        } catch {
            deleteFailure = error.localizedDescription
        }
    }

    func showFile() {
        guard !isDeleted else { return }
        NSWorkspace.shared.activateFileViewerSelecting([result.file])
    }
}

/// Coming from another password manager: choose the export, look at what
/// Chjave understood, write it in one change.
extension ManagerModel {
    var canImport: Bool {
        screen == .main && sheet == nil && form == nil && importing == nil
    }

    /// Asks for the exported file, over the window.
    func chooseImportFile() {
        guard screen == .main, sheet == nil, form == nil else { return }
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.commaSeparatedText, .plainText]
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = false
        panel.message = String(localized: .importPanelMessage)
        panel.prompt = String(localized: .importPanelPrompt)
        let open: (NSApplication.ModalResponse) -> Void = { [weak self] response in
            guard response == .OK, let url = panel.url else { return }
            self?.openImport(url)
        }
        if let window = NSApp.keyWindow {
            panel.beginSheetModal(for: window, completionHandler: open)
        } else {
            panel.begin(completionHandler: open)
        }
    }

    /// Reads the file and shows what it holds. Nothing is written yet.
    func openImport(_ url: URL) {
        Task {
            do {
                let text = try await offMain { try Self.readText(url) }
                let preview = try await vault.previewImport(text)
                importing = ImportModel(file: url, preview: preview, vault: vault)
            } catch {
                // Shown in place of the lines: what was tried, and why it failed.
                importing = ImportModel(
                    file: url, preview: ImportPreview(format: .unknown, columns: [], rows: []), vault: vault,
                    error: error)
            }
        }
    }

    /// An export is UTF-8; an old one from Windows may not be.
    private nonisolated static func readText(_ url: URL) throws -> String {
        let data = try Data(contentsOf: url)
        if let text = String(data: data, encoding: .utf8) { return text }
        if let text = String(data: data, encoding: .windowsCP1252) { return text }
        throw CocoaError(.fileReadInapplicableStringEncoding)
    }

    func cancelImport() {
        importing = nil
    }

    /// Writes the ticked lines, then says what was done and what is left
    /// on the disk.
    func confirmImport() {
        guard let importing, !importing.toImport.isEmpty else { return }
        Task {
            if let result = await importing.run() {
                if self.importing === importing { self.importing = nil }
                sheet = .imported(ImportDone(result: result))
                await journal.refresh()
            }
        }
    }
}
