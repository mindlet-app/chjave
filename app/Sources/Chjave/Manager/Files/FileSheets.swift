import ChjaveCore
import ChjaveKit
import SwiftUI

struct FileSheetView: View {
    let model: ManagerModel
    let file: FileSheet

    var body: some View {
        switch file {
        case .add(let add): AddFilesSheet(model: model, add: add)
        case .rename(let rename): RenameFileSheet(model: model, rename: rename)
        case .delete(let delete): DeleteFileSheet(model: model, delete: delete)
        }
    }
}

/// Before files join an entry: the content is encrypted, not the name. It
/// can be changed here, and never quite taken back later.
private struct AddFilesSheet: View {
    let model: ManagerModel
    @Bindable var add: AddFilesModel
    @FocusState private var focus: Int?

    var body: some View {
        SheetFrame(
            kicker: .filesLabel, title: Text(.filesAddTitle(count: add.items.count, path: add.path)), width: 600,
            focused: focus
        ) {
            Banner(.filesAddNames)
            ForEach($add.items) { $item in
                VStack(alignment: .leading, spacing: 10) {
                    if item.id != add.items.first?.id { Rule().padding(.bottom, 8) }
                    fields($item)
                }
                .id(item.id)
            }
            if let failure = add.failure { Banner(failure) }
        } info: {
            Text(.filesAddReminder)
                .font(Theme.sans(12))
                .foregroundStyle(Color.secondaryInk)
                .fixedSize(horizontal: false, vertical: true)
        } buttons: {
            ActionButton(title: .editCancel, kind: .secondary, key: "ESC") { model.closeSheet() }.disabled(add.isWorking)
            ActionButton(title: add.isWorking ? .filesAdding : .filesAdd, key: "↵") { model.confirmAddFiles() }
                .disabled(!add.canAdd)
        }
        .onAppear { focus = add.items.first?.id }
    }

    @ViewBuilder
    private func fields(_ item: Binding<AddFilesModel.Item>) -> some View {
        let file = item.wrappedValue
        let problem = add.problem(of: file)
        HStack(alignment: .bottom, spacing: 12) {
            Field(
                label: .filesName, text: item.name, error: problem == .invalidName ? .filesNameInvalid : nil,
                id: file.id, focus: $focus
            ) {
                if !file.isFolder { SystemLabel(verbatim: Formats.size(file.size)) }
            }
            if add.items.count > 1 {
                Button {
                    add.remove(file)
                } label: {
                    Icon(.Icons.x).foregroundStyle(Color.secondaryInk).frame(width: 24, height: 38)
                        .contentShape(Rectangle())
                }
                .buttonStyle(PressedStyle())
                .help(Text(.filesLeaveOut))
                .accessibilityLabel(Text(.filesLeaveOut))
            }
        }
        switch problem {
        case .folder: Banner(.filesFolder, kind: .danger)
        case .tooBig:
            Banner(.filesTooBig(size: Formats.size(file.size), limit: Formats.size(AddFilesModel.limits.limit)), kind: .danger)
        case .sameName: Banner(.filesSameName, kind: .danger)
        case .invalidName, nil:
            if add.isHeavy(file) { Banner(.filesHeavy(size: Formats.size(file.size)), kind: .warning) }
        }
        if let known = add.collision(of: file) {
            VStack(alignment: .leading, spacing: 8) {
                Text(.filesTaken(name: known)).font(Theme.sans(13)).foregroundStyle(Color.ink)
                Segmented(
                    options: [(false, .filesKeepBoth), (true, .filesReplace)], selection: item.replaces)
                Text(file.replaces ? .filesReplaceHelp : .filesKeepBothHelp(name: add.finalName(of: file)))
                    .font(Theme.sans(12))
                    .foregroundStyle(Color.secondaryInk)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}

private struct RenameFileSheet: View {
    let model: ManagerModel
    @Bindable var rename: RenameFileModel
    @FocusState private var focus: Bool?

    var body: some View {
        SheetFrame(kicker: .filesLabel, title: Text(.filesRenameTitle(name: rename.name)), width: 560) {
            Field(.filesName, text: $rename.newName, error: error, help: .filesRenameHelp, id: true, focus: $focus)
            if let failure = rename.failure { Banner(failure) }
        } info: {
            Text(verbatim: rename.path).font(Theme.mono(12)).foregroundStyle(Color.secondaryInk).lineLimit(1)
        } buttons: {
            ActionButton(title: .editCancel, kind: .secondary, key: "ESC") { model.closeSheet() }
            ActionButton(title: .filesRename, key: "↵") { model.confirmRenameFile() }.disabled(!rename.canRename)
        }
        .onAppear { focus = true }
    }

    private var error: LocalizedStringResource? {
        if !rename.isValid { return .filesNameInvalid }
        return rename.collision.map { .filesTaken(name: $0) }
    }
}

/// Confirmed with the key that asked for it, as for an entry. It says what
/// Git keeps.
private struct DeleteFileSheet: View {
    let model: ManagerModel
    let delete: DeleteFileModel

    var body: some View {
        let hasHistory = model.vault.syncStatus?.isRepository == true
        SheetFrame(kicker: .deleteKicker, title: Text(.deleteTitle(path: delete.name)), width: 600) {
            Text(.filesDeleteLead(path: delete.path))
                .font(Theme.sans(14))
                .foregroundStyle(Color.ink)
                .lineSpacing(4)
                .fixedSize(horizontal: false, vertical: true)
            VStack(alignment: .leading, spacing: 14) {
                if hasHistory {
                    Fact(icon: .Icons.history, title: .filesDeleteRecoverTitle, text: .filesDeleteRecoverDetail)
                    Rule()
                    Fact(icon: .Icons.warn, title: .filesDeleteKeptTitle, text: .filesDeleteKeptDetail)
                } else {
                    Fact(icon: .Icons.warn, title: .deleteFinalTitle, text: .filesDeleteFinal)
                }
            }
            .padding(16)
            .background(Color.surface)
            .border(Color.hairline, width: 1)
            if let failure = delete.failure { Banner(failure) }
        } info: {
            Text(.deleteReminder).font(Theme.sans(12)).foregroundStyle(Color.secondaryInk)
        } buttons: {
            ActionButton(title: .editCancel, kind: .secondary, key: "ESC") { model.closeSheet() }
            ActionButton(title: .deleteConfirm, kind: .danger, key: "⌘⌫", icon: .Icons.trash) { model.confirmDeleteFile() }
                .disabled(delete.isWorking)
        }
    }
}
