import AppKit
import ChjaveCore
import SwiftUI

/// The import, in place of the whole window: on the left what Chjave
/// understood of the file, on the right each account with the folder it
/// would go to. Duplicates and unreadable lines are shown, unticked, not
/// swallowed.
struct ImportView: View {
    let model: ManagerModel
    let importing: ImportModel

    static let sideWidth: CGFloat = 300

    var body: some View {
        VStack(spacing: 0) {
            head
            Rule(strong: true)
            HStack(spacing: 0) {
                side
                table
            }
            foot
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Color.paper)
    }

    // MARK: Head

    private var head: some View {
        HStack(alignment: .bottom, spacing: 12) {
            VStack(alignment: .leading, spacing: 2) {
                SystemLabel(.importKicker)
                Text(
                    importing.isUnderstood
                        ? String(localized: .importTitle(count: importing.toImport.count))
                        : String(localized: .importNotUnderstoodTitle)
                )
                .font(Theme.sans(24, weight: .semibold))
                .kerning(-0.24)
                .foregroundStyle(Color.ink)
            }
            Spacer(minLength: 12)
            Text(.importLead)
                .font(Theme.sans(13))
                .foregroundStyle(Color.secondaryInk)
                .multilineTextAlignment(.trailing)
                .frame(maxWidth: 420, alignment: .trailing)
        }
        .padding(.horizontal, 24)
        .padding(.vertical, 14)
    }

    // MARK: The file

    private var side: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 8) {
                SystemLabel(.importSource)
                Text(verbatim: Self.formatName(importing.preview.format))
                    .font(Theme.sans(14, weight: .semibold))
                    .foregroundStyle(Color.ink)
                    .padding(.bottom, 6)
                SystemLabel(.importFile)
                Text(verbatim: Formats.tilde(importing.file.path))
                    .font(Theme.mono(12))
                    .foregroundStyle(Color.ink)
                    .lineLimit(2)
                    .truncationMode(.middle)
                HStack(spacing: 8) {
                    Rectangle().fill(Color.warning).frame(width: 8, height: 8)
                    SystemLabel(.importClearOnDisk(count: importing.lines.count), color: .ink)
                }
                ActionButton(title: .importOtherFile, kind: .secondary, size: .small, key: "⌘O") { model.chooseImportFile() }
                    .padding(.bottom, 6)
                SystemLabel(.importColumns)
                VStack(alignment: .leading, spacing: 3) {
                    ForEach(Array(importing.preview.columns.enumerated()), id: \.offset) { _, column in
                        HStack(spacing: 8) {
                            Text(verbatim: column.header)
                                .font(Theme.mono(12))
                                .foregroundStyle(Color.ink)
                                .frame(width: 104, alignment: .leading)
                                .lineLimit(1)
                            Icon(.Icons.right, size: 12).foregroundStyle(Color.secondaryInk)
                            Text(Self.fieldName(column.field))
                                .font(Theme.sans(13))
                                .foregroundStyle(Color.ink)
                        }
                    }
                }
                .padding(.bottom, 6)
                SystemLabel(.importHowTo)
                Text(Self.howTo(importing.preview.format))
                    .font(Theme.sans(12))
                    .foregroundStyle(Color.secondaryInk)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .padding(.leading, 24)
            .padding(.trailing, 20)
            .padding(.vertical, 20)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .scrollIndicators(.never)
        .frame(width: Self.sideWidth)
        .frame(maxHeight: .infinity)
        .background(Color.surface)
        .overlay(alignment: .trailing) { Rectangle().fill(Color.hairline).frame(width: 1) }
    }

    // MARK: The accounts

    @ViewBuilder
    private var table: some View {
        if let failure = importing.failure, !importing.isUnderstood {
            Message(failure)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        } else if !importing.isUnderstood {
            Message(label: .importKicker, title: .importNotUnderstoodTitle, detail: .importNotUnderstoodDetail)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        } else {
            VStack(spacing: 0) {
                HStack(spacing: ImportWidths.gap) {
                    Color.clear.frame(width: ImportWidths.tick, height: 1)
                    SystemLabel(.importColumnName).frame(width: ImportWidths.name, alignment: .leading)
                    SystemLabel(.importColumnUsername).frame(width: ImportWidths.username, alignment: .leading)
                    SystemLabel(.importColumnOtp).frame(width: ImportWidths.otp, alignment: .leading)
                    SystemLabel(.importColumnFolder).frame(width: ImportWidths.folder, alignment: .leading)
                    SystemLabel(.importColumnState).frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.horizontal, 24)
                .padding(.top, 10)
                .padding(.bottom, 8)
                Rule(strong: true)
                ScrollViewReader { proxy in
                    ScrollView {
                        LazyVStack(spacing: 0) {
                            ForEach(importing.lines) { line in
                                ImportLineRow(importing: importing, line: line, isSelected: line.id == importing.selection)
                                    .id(line.id)
                            }
                        }
                    }
                    .scrollIndicators(.never)
                    .onChange(of: importing.selection) { _, selection in proxy.scrollTo(selection) }
                }
                if let failure = importing.failure {
                    Banner(failure).padding(16)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        }
    }

    // MARK: Foot

    private var foot: some View {
        HStack(spacing: 10) {
            KeyHint(key: "↑↓", action: .footerBrowse)
            KeyHint(key: "ESPACE", action: .importKeyTick)
            KeyHint(key: "⌘1…4", action: .importKeyFolder)
            Spacer(minLength: 10)
            SystemLabel(verbatim: counts, color: .ink)
            ActionButton(title: .editCancel, kind: .secondary, key: "ESC") { model.cancelImport() }
            ActionButton(title: .importConfirm(count: importing.toImport.count), key: "⌘↵") { model.confirmImport() }
                .disabled(importing.toImport.isEmpty || importing.isImporting)
        }
        .padding(.horizontal, 24)
        .padding(.vertical, 12)
        .background(Color.surface)
        .overlay(alignment: .top) { Rule() }
    }

    // MARK: Words

    /// "38 to import · 2 already there · 1 unreadable".
    private var counts: String {
        var parts = [String(localized: .importCountToImport(count: importing.toImport.count))]
        if importing.existingCount > 0 { parts.append(String(localized: .importCountExisting(count: importing.existingCount))) }
        if importing.unreadableCount > 0 {
            parts.append(String(localized: .importCountUnreadable(count: importing.unreadableCount)))
        }
        return parts.joined(separator: " · ")
    }

    static func formatName(_ format: ImportFormat) -> String {
        switch format {
        case .apple: "Apple Mots de passe"
        case .bitwarden: "Bitwarden"
        case .onePassword: "1Password"
        case .chrome: "Chrome"
        case .firefox: "Firefox"
        case .other: String(localized: .importFormatOther)
        case .unknown: String(localized: .importFormatUnknown)
        }
    }

    static func fieldName(_ field: ImportField) -> LocalizedStringResource {
        switch field {
        case .title: .importFieldName
        case .url: .detailUrl
        case .username: .detailUsername
        case .password: .detailPassword
        case .notes: .detailNotes
        case .otp: .detailOtp
        case .folder: .importFieldFolder
        case .kind: .importFieldKind
        }
    }

    static func howTo(_ format: ImportFormat) -> LocalizedStringResource {
        switch format {
        case .bitwarden: .importHowToBitwarden
        case .onePassword: .importHowToOnePassword
        case .chrome: .importHowToChrome
        case .firefox: .importHowToFirefox
        default: .importHowToApple
        }
    }
}

/// The widths of the table, shared by its head and its lines.
private enum ImportWidths {
    static let gap: CGFloat = 12
    static let tick: CGFloat = 16
    static let name: CGFloat = 210
    static let username: CGFloat = 190
    static let otp: CGFloat = 44
    static let folder: CGFloat = 150
}

/// One account of the file.
private struct ImportLineRow: View {
    let importing: ImportModel
    let line: ImportModel.Line
    let isSelected: Bool

    var body: some View {
        let ink = isSelected ? Color.onHighlight : line.isOn ? Color.ink : Color.secondaryInk
        let quiet = isSelected ? Color.onHighlight : Color.secondaryInk
        VStack(spacing: 0) {
            HStack(spacing: ImportWidths.gap) {
                tick.frame(width: ImportWidths.tick)
                Text(verbatim: line.state == .unreadable || line.state == .notALogin ? title : line.name)
                    .font(Theme.sans(13.5, weight: .medium))
                    .foregroundStyle(ink)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .frame(width: ImportWidths.name, alignment: .leading)
                Text(verbatim: line.username.isEmpty ? String(localized: .importNone) : line.username)
                    .font(Theme.sans(13))
                    .foregroundStyle(quiet)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .frame(width: ImportWidths.username, alignment: .leading)
                // Always there, empty or not: the columns stay in line.
                ZStack(alignment: .leading) {
                    Color.clear.frame(height: 1)
                    if line.row.secret.otpUri != nil {
                        Tag(text: .tagOtp, color: isSelected ? .onHighlight : line.isOn ? .ink : nil)
                    }
                }
                .frame(width: ImportWidths.otp, alignment: .leading)
                folderChip(ink: ink, quiet: quiet).frame(width: ImportWidths.folder, alignment: .leading)
                SystemLabel(state, color: isSelected || line.state == .new ? ink : .secondaryInk)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.horizontal, 24)
            .padding(.vertical, 7)
            .background(isSelected ? Color.highlight : Color.clear)
            .contentShape(Rectangle())
            .onTapGesture { importing.select(line.id) }
            Rule()
        }
    }

    private var title: String {
        line.row.title.isEmpty ? String(localized: .importUntitled) : line.row.title
    }

    private var tick: some View {
        Button {
            importing.select(line.id)
            importing.toggle(line.id)
        } label: {
            ZStack {
                Rectangle().fill(line.isOn ? Color.inverse : Color.clear)
                if line.isOn { Icon(.Icons.check, size: 12).foregroundStyle(Color.onInverse) }
            }
            .frame(width: 16, height: 16)
            .border(line.canImport ? Color.ink : Color.hairline, width: 1)
        }
        .buttonStyle(PressedStyle())
        .disabled(!line.canImport)
        .accessibilityAddTraits(line.isOn ? .isSelected : [])
    }

    @ViewBuilder
    private func folderChip(ink: Color, quiet: Color) -> some View {
        if line.state == .unreadable || line.state == .notALogin {
            Color.clear.frame(height: 1)
        } else {
            Menu {
                ForEach(importing.folders, id: \.self) { folder in
                    Button(folder) { importing.file(line.id, in: folder) }
                }
            } label: {
                HStack(spacing: 6) {
                    Text(verbatim: line.folder + "/")
                        .font(Theme.mono(12, weight: .medium))
                        .foregroundStyle(ink)
                        .lineLimit(1)
                        .truncationMode(.middle)
                    Icon(.Icons.down, size: 12).foregroundStyle(quiet)
                }
                .padding(.vertical, 3)
                .padding(.leading, 8)
                .padding(.trailing, 6)
                .border(line.isOn || isSelected ? ink : Color.hairline, width: 1)
            }
            .menuStyle(.button)
            .buttonStyle(.plain)
            .menuIndicator(.hidden)
            .fixedSize()
        }
    }

    private var state: LocalizedStringResource {
        switch line.state {
        case .new: .importStateNew
        case .existing: .importStateExisting
        case .notALogin: .importStateNotALogin
        case .unreadable: .importStateUnreadable(line: Int(line.row.line))
        }
    }
}

/// After the import: what was done in three lines, then the file, still
/// there in clear. The only red frame of the app.
struct ImportDoneSheet: View {
    let model: ManagerModel
    let done: ImportDone

    private var result: ImportResult { done.result }

    var body: some View {
        SheetFrame(kicker: .importDoneKicker, title: Text(.importDoneTitle(count: result.created)), width: 640) {
            VStack(spacing: 10) {
                line(Text(.importDoneCreated(count: result.created)), folders)
                if result.codes > 0 {
                    Rule()
                    line(Text(.importDoneCodes(count: result.codes)), nil)
                }
                if result.skipped + result.unreadable > 0 {
                    Rule()
                    line(Text(verbatim: left), nil, icon: .Icons.info)
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 12)
            .background(Color.surface)
            .border(Color.hairline, width: 1)

            if done.isDeleted {
                HStack(spacing: 10) {
                    Icon(.Icons.check, size: 16).foregroundStyle(Color.ink)
                    Text(.importDoneDeleted)
                        .font(Theme.sans(14, weight: .semibold))
                        .foregroundStyle(Color.ink)
                }
            } else {
                VStack(alignment: .leading, spacing: 10) {
                    HStack(spacing: 10) {
                        Icon(.Icons.warn, size: 20).foregroundStyle(Color.danger)
                        Text(.importDoneClearTitle)
                            .font(Theme.sans(16, weight: .semibold))
                            .foregroundStyle(Color.ink)
                    }
                    Text(.importDoneClearDetail(file: Formats.tilde(result.file.path), count: result.total))
                        .font(Theme.sans(13.5))
                        .foregroundStyle(Color.ink)
                        .fixedSize(horizontal: false, vertical: true)
                    HStack(spacing: 8) {
                        ActionButton(title: .importDoneDelete, kind: .danger, key: "↵", icon: .Icons.trash) { done.deleteFile() }
                        ActionButton(title: .importDoneShow, kind: .ghost, key: "⌘⇧F") { done.showFile() }
                    }
                    if let failure = done.deleteFailure {
                        Text(verbatim: failure)
                            .font(Theme.sans(12.5))
                            .foregroundStyle(Color.danger)
                    }
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 14)
                .frame(maxWidth: .infinity, alignment: .leading)
                .overlay { Rectangle().strokeBorder(Color.danger, lineWidth: 2) }
            }
            Text(.importDoneSourceKept)
                .font(Theme.sans(12.5))
                .foregroundStyle(Color.secondaryInk)
                .fixedSize(horizontal: false, vertical: true)
        } info: {
            HStack(spacing: 8) {
                Rectangle().fill(Color.ink).frame(width: 8, height: 8)
                SystemLabel(.importDoneOneChange, color: .ink)
            }
        } buttons: {
            ActionButton(title: .importDoneClose, kind: .secondary, key: "ESC") { model.closeSheet() }
        }
    }

    /// "2 left out · 1 unreadable".
    private var left: String {
        var parts: [String] = []
        if result.skipped > 0 { parts.append(String(localized: .importDoneSkipped(count: result.skipped))) }
        if result.unreadable > 0 { parts.append(String(localized: .importCountUnreadable(count: result.unreadable))) }
        return parts.joined(separator: " · ")
    }

    private var folders: String? {
        guard !result.byFolder.isEmpty else { return nil }
        return result.byFolder.map { "\($0.folder)/ \($0.count)" }.joined(separator: " · ")
    }

    private func line(_ text: Text, _ detail: String?, icon: ImageResource = .Icons.check) -> some View {
        HStack(spacing: 10) {
            Icon(icon, size: 14).foregroundStyle(Color.ink)
            text.font(Theme.sans(14, weight: .medium)).foregroundStyle(Color.ink)
            Spacer(minLength: 8)
            if let detail { SystemLabel(verbatim: detail) }
        }
    }
}
