import ChjaveCore
import ChjaveKit
import SwiftUI

/// The files kept with an entry, at the end of its detail: a contract, a
/// `.p8` key, recovery codes. A line for each, that opens without a trace.
struct FilesSection: View {
    let model: ManagerModel
    let path: String

    private var files: FilesModel { model.files }

    /// Read again for another entry, and each time the store changes.
    private struct Version: Hashable {
        let path: String
        let revision: Int
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 20) {
                SystemLabel(.filesLabel)
                Spacer(minLength: 0)
                RowAction(label: .filesAdd, key: "⌘⇧F", icon: .Icons.plus) { model.chooseFiles() }
            }
            .frame(height: 16)
            if files.entry == path, !files.files.isEmpty {
                VStack(spacing: 0) {
                    ForEach(files.files, id: \.name) { file in
                        FileRow(model: model, file: file, isSelected: model.activeFile?.name == file.name)
                    }
                }
                // The selection goes past the text, which stays in its column.
                .padding(.horizontal, -10)
            } else {
                Text(.filesNone).font(Theme.sans(13)).foregroundStyle(Color.secondaryInk)
            }
            if let failure = files.failure {
                Banner(failure)
            } else if let saved = files.saved {
                SavedBanner(place: saved)
            }
        }
        .padding(.vertical, 13)
        .task(id: Version(path: path, revision: model.vault.revision)) { await files.load(path) }
    }
}

/// One file: its name, how much it weighs, who brought it and when.
private struct FileRow: View {
    let model: ManagerModel
    let file: EntryFile
    let isSelected: Bool

    var body: some View {
        let quiet = isSelected ? Color.onHighlight : Color.secondaryInk
        HStack(spacing: 12) {
            Icon(.Icons.file).foregroundStyle(quiet)
            VStack(alignment: .leading, spacing: 1) {
                Text(verbatim: file.name)
                    .font(Theme.sans(14, weight: .medium))
                    .foregroundStyle(isSelected ? Color.onHighlight : Color.ink)
                    .lineLimit(1)
                    .truncationMode(.middle)
                Text(verbatim: about)
                    .font(Theme.sans(12.5))
                    .foregroundStyle(quiet)
                    .lineLimit(1)
                    .truncationMode(.tail)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(isSelected ? .isSelected : [])
            HStack(spacing: 4) {
                action(.Icons.eye, .filesOpen, "␣") { model.files.open(file) }
                action(.Icons.exportFile, .filesSave, "⌘⇧S") { model.files.askWhere(file) }
                action(.Icons.pencil, .filesRename, "⌘E") { model.askRenameFile(file) }
                action(.Icons.trash, .deleteConfirm, "⌘⌫") { model.askDeleteFile(file) }
            }
            .foregroundStyle(quiet)
        }
        .padding(.leading, 10)
        .padding(.trailing, 4)
        .padding(.vertical, 6)
        .background(isSelected ? Color.highlight : Color.clear)
        .contentShape(Rectangle())
        .onTapGesture(count: 2) { model.files.open(file) }
        .simultaneousGesture(
            TapGesture().onEnded {
                model.isFiltering = false
                model.files.select(file.name)
            })
    }

    /// "2.1 MB · today at 11:15 · Nour": the size is that of the encrypted
    /// file, the only one known without opening it.
    private var about: String {
        var parts = [Formats.size(file.size)]
        if let date = file.date { parts.append(Formats.moment(date)) }
        if let author = file.author {
            parts.append(author == model.detail.author ? String(localized: .detailYou) : Identity.name(of: author))
        }
        return parts.joined(separator: " · ")
    }

    private func action(
        _ icon: ImageResource, _ label: LocalizedStringResource, _ key: String, action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            Icon(icon).frame(width: 28, height: 28).contentShape(Rectangle())
        }
        .buttonStyle(PressedStyle())
        .help(Text(label) + Text(verbatim: "  " + key))
        .accessibilityLabel(Text(label))
    }
}

/// After "Save as": the file is in clear there, and stays.
private struct SavedBanner: View {
    let place: URL

    var body: some View {
        HStack(spacing: 12) {
            Banner(.filesSaved(place: Formats.tilde(place.path(percentEncoded: false))))
            ActionButton(title: .filesShowInFinder, kind: .secondary, size: .small) {
                NSWorkspace.shared.activateFileViewerSelecting([place])
            }
            .fixedSize()
        }
    }
}

/// In the footer of an entry that has files: the key that goes to them.
struct FilesHint: View {
    let model: ManagerModel

    var body: some View {
        if model.files.entry == model.detail.entry?.path, !model.files.files.isEmpty {
            KeyHintButton(key: "⇥", label: .filesLabel) { model.files.moveSelection(by: 1) }
        }
    }
}

/// The keys of the footer while a file is selected.
struct FileHints: View {
    let model: ManagerModel
    let file: EntryFile

    var body: some View {
        KeyHint(key: "↑↓", action: .footerBrowse)
        KeyHintButton(key: "␣", label: .filesOpen) { model.files.open(file) }
        KeyHintButton(key: "⌘⇧S", label: .filesSave) { model.files.askWhere(file) }
        KeyHintButton(key: "⌘E", label: .filesRename) { model.askRenameFile(file) }
        KeyHintButton(key: "⌘⌫", label: .footerDelete) { model.askDeleteFile(file) }
        KeyHintButton(key: "ESC", label: .footerBack) { model.files.select(nil) }
    }
}

extension View {
    /// Files dropped anywhere on an entry join it, and the one asked for
    /// shows in Quick Look.
    func takesFiles(_ model: ManagerModel) -> some View { modifier(TakesFiles(model: model)) }
}

private struct TakesFiles: ViewModifier {
    let files: FilesModel
    let model: ManagerModel

    init(model: ManagerModel) {
        self.model = model
        files = model.files
    }

    func body(content: Content) -> some View {
        content
            .overlay {
                if files.isTargeted, model.canAddFiles, let entry = model.detail.entry {
                    ZStack(alignment: .bottom) {
                        Rectangle().strokeBorder(Color.highlight, lineWidth: 3)
                        HStack(spacing: 8) {
                            Icon(.Icons.file)
                            Text(.filesDrop(path: entry.path)).font(Theme.sans(13, weight: .medium)).lineLimit(1)
                        }
                        .foregroundStyle(Color.onHighlight)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 8)
                        .background(Color.highlight)
                        .padding(24)
                    }
                    .allowsHitTesting(false)
                }
            }
            .dropDestination(for: URL.self) { urls, _ in
                model.addFiles(urls)
            } isTargeted: { files.isTargeted = $0 }
            .onDisappear { files.closePreview() }
    }
}
