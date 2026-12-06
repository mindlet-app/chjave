import ChjaveCore
import SwiftUI

/// The choice after a conflict: for each field both sides changed, the
/// version that is true. The fields that agree are folded below. The
/// secrets stay masked until `⌘R`, then show side by side.
struct ConflictSheet: View {
    let model: ManagerModel
    let conflict: ConflictModel

    var body: some View {
        SheetFrame(kicker: kicker, title: Text(title), width: 800) {
            if conflict.isLoading {
                Text(.conflictLoading)
                    .font(Theme.sans(14))
                    .foregroundStyle(Color.secondaryInk)
            } else if let failure = conflict.failure {
                Banner(failure)
            } else if conflict.items.isEmpty {
                Text(.conflictNothing)
                    .font(Theme.sans(14))
                    .foregroundStyle(Color.ink)
                    .fixedSize(horizontal: false, vertical: true)
            } else {
                Text(lead)
                    .font(Theme.sans(14))
                    .foregroundStyle(Color.ink)
                    .lineSpacing(4)
                    .fixedSize(horizontal: false, vertical: true)
                ScrollView {
                    VStack(alignment: .leading, spacing: 22) {
                        ForEach(conflict.items) { item in
                            ItemChoice(conflict: conflict, item: item, showsPath: conflict.items.count > 1)
                        }
                    }
                }
                .scrollIndicators(.never)
                .scrollBounceBehavior(.basedOnSize)
                .frame(maxHeight: 440)
                .fixedSize(horizontal: false, vertical: true)
                if let failure = conflict.saveFailure {
                    Banner(failure)
                }
            }
        } info: {
            if !conflict.rows.isEmpty {
                HStack(spacing: 14) {
                    KeyHint(key: "↑↓", action: .conflictKeyField)
                    KeyHint(key: "← →", action: .conflictKeyVersion)
                }
            }
        } buttons: {
            ActionButton(title: .conflictLater, kind: .secondary, key: "ESC") { model.closeSheet() }
            ActionButton(title: .conflictConfirm, key: "⌘↵") { model.confirmSettle() }
                .disabled(conflict.items.isEmpty || conflict.isSaving)
        }
    }

    private var kicker: LocalizedStringResource {
        conflict.items.count > 1
            ? .conflictKickerMany(count: conflict.items.count)
            : .conflictKicker(path: conflict.items.first?.path ?? "")
    }

    private var title: LocalizedStringResource {
        conflict.items.count > 1 ? .conflictTitleMany : .conflictTitle
    }

    private var lead: LocalizedStringResource {
        if conflict.theirsIsMine { return .conflictLeadOtherMac }
        return .conflictLead(name: Formats.name(of: conflict.theirsAuthor ?? ""))
    }
}

/// One entry: its two sides, then what they agree on.
private struct ItemChoice: View {
    let conflict: ConflictModel
    let item: ConflictModel.Item
    let showsPath: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            if showsPath {
                Text(verbatim: item.path)
                    .font(Theme.mono(13))
                    .foregroundStyle(Color.ink)
            }
            HStack(spacing: 12) {
                Color.clear.frame(width: 104, height: 1)
                side(.mine)
                side(.theirs)
            }
            ForEach(item.differences, id: \.self) { field in
                let row = ConflictModel.Row(path: item.path, field: field)
                HStack(alignment: .center, spacing: 12) {
                    SystemLabel(Self.label(field, isDev: item.mine?.env?.nonBlank != nil), color: conflict.focus == row ? .ink : .secondaryInk)
                        .frame(width: 104, alignment: .leading)
                    ChoiceCell(conflict: conflict, item: item, row: row, side: .mine)
                    ChoiceCell(conflict: conflict, item: item, row: row, side: .theirs)
                }
            }
            if !item.sames.isEmpty {
                Rule().padding(.vertical, 4)
                ForEach(item.sames, id: \.self) { field in
                    HStack(spacing: 12) {
                        SystemLabel(Self.label(field, isDev: item.mine?.env?.nonBlank != nil))
                            .frame(width: 104, alignment: .leading)
                        Text(verbatim: same(field))
                            .font(Theme.sans(13.5))
                            .foregroundStyle(Color.ink)
                            .lineLimit(1)
                            .truncationMode(.tail)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        SystemLabel(.historySame)
                    }
                    .padding(.vertical, 2)
                }
            }
        }
    }

    private func side(_ side: ConflictModel.Side) -> some View {
        let author = item.version(side)?.commit.author ?? ""
        return HStack(spacing: 8) {
            Avatar(name: author, solid: side == .mine)
            SystemLabel(side == .mine ? .conflictMine : theirs(author), color: .ink)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func theirs(_ author: String) -> LocalizedStringResource {
        if conflict.theirsIsMine { return .conflictTheirsOtherMac }
        let name = Formats.name(of: author)
        // French elides before a vowel: « celle d'Anthony ».
        let vowel = name.first.map { "aeiouyhàâéèêëîïôöûüAEIOUYHÀÂÉÈÊËÎÏÔÖÛÜ".contains($0) } ?? false
        return vowel ? .conflictTheirsVowel(name: name) : .conflictTheirs(name: name)
    }

    /// What both sides say. A password, even the same, is never shown.
    private func same(_ field: String) -> String {
        guard let mine = item.mine else { return "" }
        let value = ConflictModel.value(of: field, in: mine)
        switch field {
        case "password": return String(repeating: "•", count: 14)
        case "otp": return HistoryModel.otpName(value)
        default: return value.replacingOccurrences(of: "\n", with: " ")
        }
    }

    static func label(_ field: String, isDev: Bool) -> LocalizedStringResource {
        switch field {
        case ConflictModel.wholeEntry: .conflictFieldEntry
        case "password": isDev ? .detailValue : .detailPassword
        case "username": .detailUsername
        case "url": .detailUrl
        case "otp": .detailOtp
        case "env": .historyFieldEnv
        case "expires": .historyFieldExpires
        default: .detailNotes
        }
    }
}

/// One side of one field: its value, who wrote it and when. Clicking it
/// chooses it.
private struct ChoiceCell: View {
    let conflict: ConflictModel
    let item: ConflictModel.Item
    let row: ConflictModel.Row
    let side: ConflictModel.Side

    private var isOn: Bool { conflict.choice(for: row) == side }

    var body: some View {
        Button {
            conflict.choose(side, for: row)
        } label: {
            HStack(alignment: .top, spacing: 12) {
                ZStack {
                    Rectangle().fill(isOn ? Color.inverse : Color.clear)
                    if isOn { Rectangle().fill(Color.onInverse).frame(width: 8, height: 8) }
                }
                .frame(width: 16, height: 16)
                .border(Color.ink, width: 1)
                .padding(.top, 2)
                VStack(alignment: .leading, spacing: 4) {
                    value
                    SystemLabel(verbatim: who, color: isOn ? .ink : .secondaryInk)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 12)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(isOn ? Color.paper : Color.clear)
            .overlay { Rectangle().strokeBorder(isOn ? Color.ink : Color.hairline, lineWidth: isOn ? 2 : 1) }
            .contentShape(Rectangle())
        }
        .buttonStyle(PressedStyle())
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }

    private var who: String {
        guard let version = item.version(side) else { return String(localized: side == .mine ? .conflictYou : .conflictThem) }
        let name = side == .mine ? String(localized: .conflictYou) : Formats.name(of: version.commit.author)
        return "\(name) · \(Formats.moment(version.commit.date))"
    }

    @ViewBuilder
    private var value: some View {
        if let secret = item.secret(side) {
            let text = ConflictModel.value(of: row.field, in: secret)
            if row.field == ConflictModel.wholeEntry {
                plain(String(localized: .conflictKept), quiet: false)
            } else if row.field == "password" {
                HStack(spacing: 8) {
                    if conflict.isRevealed {
                        Text(verbatim: text)
                            .font(Theme.mono(13.5))
                            .foregroundStyle(Color.ink)
                            .lineLimit(1)
                            .truncationMode(.middle)
                    } else {
                        Text(verbatim: String(repeating: "•", count: 14))
                            .font(Theme.sans(16))
                            .kerning(2.5)
                            .foregroundStyle(Color.ink)
                            .accessibilityLabel(Text(.detailPassword))
                    }
                    Spacer(minLength: 6)
                    Icon(conflict.isRevealed ? .Icons.eyeoff : .Icons.eye, size: 14)
                        .foregroundStyle(Color.secondaryInk)
                    KeyCap(key: "⌘R", color: .secondaryInk)
                }
            } else if text.isEmpty {
                plain(String(localized: .conflictNone), quiet: true)
            } else if row.field == "otp" {
                plain(HistoryModel.otpName(text), quiet: false)
            } else {
                plain(text, quiet: false)
            }
        } else {
            plain(String(localized: .conflictDeleted), quiet: true)
        }
    }

    private func plain(_ text: String, quiet: Bool) -> some View {
        Text(verbatim: text)
            .font(Theme.sans(13.5))
            .foregroundStyle(quiet ? Color.secondaryInk : Color.ink)
            .lineLimit(3)
            .fixedSize(horizontal: false, vertical: true)
    }
}
