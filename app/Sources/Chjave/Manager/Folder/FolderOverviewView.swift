import ChjaveCore
import ChjaveKit
import SwiftUI

/// What a folder holds: its secrets for developers, its accounts by
/// subfolder, its last change. Each line opens what it names.
struct FolderOverviewView: View {
    let model: ManagerModel
    let folder: FolderModel

    private var overview: FolderOverviewModel { folder.overview }

    var body: some View {
        if overview.isLoaded {
            VStack(alignment: .leading, spacing: 26) {
                if !overview.keys.isEmpty { keys }
                if overview.accountCount > 0 { accounts }
                if let change = overview.lastChange { lastChange(change) }
                if overview.unknownCount > 0, folder.isReadable {
                    note(.overviewLearns(count: overview.unknownCount)).padding(.top, -10)
                }
            }
            .padding(.bottom, 34)
        }
    }

    // MARK: The three parts

    private var keys: some View {
        part([String(localized: .overviewKeys(count: overview.keyCount))]) {
            ForEach(overview.keys, id: \.path) { entry in
                line(.entry(entry.path)) { KeyLine(entry: entry, place: overview.name(of: entry.path), isSelected: $0) }
            }
            if overview.hiddenKeyCount > 0 { more(overview.hiddenKeyCount) }
        }
    }

    private var accounts: some View {
        let count = String(localized: .listAccounts(count: overview.accountCount))
        let otp = overview.otpCount > 0 ? [String(localized: .overviewOtp(count: overview.otpCount))] : []
        return part([count] + otp) {
            ForEach(overview.groups) { group in
                if !group.name.isEmpty { subtitle(group.name) }
                ForEach(group.accounts, id: \.path) { entry in
                    line(.entry(entry.path)) { isSelected in
                        AccountLine(
                            entry: entry, name: overview.name(of: entry.path, under: group), isSelected: isSelected
                        ) { model.openSite(of: entry) }
                    }
                }
            }
            if overview.hiddenAccountCount > 0 { more(overview.hiddenAccountCount) }
            ForEach(overview.places, id: \.folder) { place in
                line(.place(place.folder)) { PlaceLine(place: place, isSelected: $0) }
            }
        }
    }

    private func lastChange(_ change: Journal.Line) -> some View {
        part([String(localized: .overviewLastChange)]) {
            if overview.changedEntry == nil {
                // About something that is not an entry of this folder: nothing to open.
                ChangeLine(change: change, isSelected: false)
                Rule()
            } else {
                line(.change) { ChangeLine(change: change, isSelected: $0) }
            }
        }
    }

    // MARK: What they are made of

    /// "4 ACCOUNTS · 2 WITH 2FA", then its lines.
    private func part(_ title: [String], @ViewBuilder lines: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            SystemLabel(verbatim: title.joined(separator: " · "), color: .ink).padding(.bottom, 7)
            Rule(strong: true)
            lines()
        }
    }

    private func subtitle(_ name: String) -> some View {
        VStack(spacing: 0) {
            HStack(spacing: 6) {
                Icon(.Icons.folder, size: 11).foregroundStyle(Color.secondaryInk)
                SystemLabel(verbatim: name)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 10)
            .padding(.top, 12)
            .padding(.bottom, 6)
            Rule()
        }
    }

    /// A line the keys reach and a click opens.
    private func line(_ line: FolderLine, @ViewBuilder content: (Bool) -> some View) -> some View {
        let isSelected = folder.selectedLine == line
        return VStack(spacing: 0) {
            content(isSelected)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(isSelected ? Color.highlight : Color.clear)
                .contentShape(Rectangle())
                .onTapGesture {
                    folder.select(line)
                    model.open(line)
                }
            Rule()
        }
        .id(line)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(isSelected ? [.isButton, .isSelected] : .isButton)
    }

    private func more(_ count: Int) -> some View {
        Text(.overviewMore(count: count))
            .font(Theme.sans(13))
            .foregroundStyle(Color.secondaryInk)
            .padding(.horizontal, 10)
            .padding(.top, 9)
    }

    private func note(_ text: LocalizedStringResource) -> some View {
        HStack(alignment: .top, spacing: 10) {
            Icon(.Icons.info, size: 14).foregroundStyle(Color.secondaryInk).padding(.top, 1)
            Text(text)
                .font(Theme.sans(13))
                .foregroundStyle(Color.secondaryInk)
                .fixedSize(horizontal: false, vertical: true)
        }
    }
}

/// A secret for developers: its variable, where it is, when it expires.
private struct KeyLine: View {
    let entry: Entry
    /// "dev/stripe-test".
    let place: String
    let isSelected: Bool

    var body: some View {
        let ink = isSelected ? Color.onHighlight : Color.ink
        let quiet = isSelected ? Color.onHighlight : Color.secondaryInk
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 2) {
                Text(verbatim: entry.env ?? entry.name)
                    .font(entry.env == nil ? Theme.sans(14, weight: .medium) : Theme.mono(13))
                    .foregroundStyle(ink)
                    .frame(height: 18)
                Text(verbatim: place)
                    .font(Theme.sans(12))
                    .foregroundStyle(quiet)
                    .frame(height: 16)
            }
            .lineLimit(1)
            .truncationMode(.middle)
            Spacer(minLength: 0)
            expiry(ink: ink, quiet: quiet).lineLimit(1).fixedSize()
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 7)
    }

    @ViewBuilder
    private func expiry(ink: Color, quiet: Color) -> some View {
        if let expires = entry.expires {
            VStack(alignment: .trailing, spacing: 2) {
                Text(verbatim: Formats.expiryDay(expires)).font(Theme.sans(13)).foregroundStyle(ink).frame(height: 18)
                if let expiry = entry.expiry {
                    Text(expiry.words)
                        .font(Theme.sans(12, weight: expiry.isDue ? .semibold : .regular))
                        .foregroundStyle(
                            isSelected ? quiet : expiry.isOverdue ? Color.danger : expiry.isDue ? Color.warning : quiet)
                        .frame(height: 16)
                }
            }
        } else {
            Text(entry.hasOtp == nil ? .overviewNotOpened : .setupKeyNoExpiry).font(Theme.sans(12)).foregroundStyle(quiet)
        }
    }
}

/// An account: its name, whether it has a 2FA code, its website to open.
private struct AccountLine: View {
    let entry: Entry
    let name: String
    let isSelected: Bool
    let openSite: () -> Void

    var body: some View {
        let quiet = isSelected ? Color.onHighlight : Color.secondaryInk
        HStack(spacing: 8) {
            Text(verbatim: name)
                .font(Theme.sans(14, weight: .medium))
                .foregroundStyle(isSelected ? Color.onHighlight : Color.ink)
                .lineLimit(1)
                .truncationMode(.middle)
                .layoutPriority(1)
            if entry.hasOtp == true { Tag(text: .tagOtp, color: isSelected ? .onHighlight : nil).fixedSize() }
            Spacer(minLength: 8)
            if let website = entry.website {
                Button(action: openSite) {
                    HStack(spacing: 6) {
                        Text(verbatim: Formats.host(website)).lineLimit(1).truncationMode(.middle)
                        Icon(.Icons.ext, size: 13)
                        if isSelected { KeyCap(key: "⌘O", color: .onHighlight) }
                    }
                    .foregroundStyle(quiet)
                    .contentShape(Rectangle())
                }
                .buttonStyle(PressedStyle())
                .help(Text(.menuBarOpenAddress))
            } else if entry.hasOtp == nil {
                Text(.overviewNotOpened).foregroundStyle(quiet).fixedSize()
            } else if entry.site == nil {
                Text(.overviewSiteUnknown).foregroundStyle(quiet).fixedSize()
            }
        }
        .font(Theme.sans(12.5))
        .padding(.horizontal, 10)
        .frame(height: 35)
    }
}

/// A subfolder of a large folder, in one line: what is in there.
private struct PlaceLine: View {
    let place: Place
    let isSelected: Bool

    var body: some View {
        let quiet = isSelected ? Color.onHighlight : Color.secondaryInk
        HStack(spacing: 8) {
            Icon(.Icons.folder, size: 13).foregroundStyle(quiet)
            Text(verbatim: place.name)
                .font(Theme.sans(14, weight: .medium))
                .foregroundStyle(isSelected ? Color.onHighlight : Color.ink)
                .lineLimit(1)
                .truncationMode(.middle)
            Spacer(minLength: 8)
            Text(verbatim: counts).font(Theme.sans(12.5)).foregroundStyle(quiet).lineLimit(1).layoutPriority(1)
            Icon(.Icons.right, size: 12).foregroundStyle(quiet)
        }
        .padding(.horizontal, 10)
        .frame(height: 35)
    }

    /// "8 accounts · 2 with 2FA · 1 secret".
    private var counts: String {
        let otp = place.accounts.count { $0.hasOtp == true }
        let parts: [LocalizedStringResource?] = [
            place.accounts.isEmpty ? nil : .listAccounts(count: place.accounts.count),
            otp == 0 ? nil : .overviewOtp(count: otp),
            place.keys == 0 ? nil : .listSecrets(count: Int(place.keys)),
        ]
        return parts.compactMap { $0.map { String(localized: $0) } }.joined(separator: " · ")
    }
}

/// The last change: who, what, when.
private struct ChangeLine: View {
    let change: Journal.Line
    let isSelected: Bool

    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Avatar(name: change.commit.author, solid: change.isMine, onSelection: isSelected)
            VStack(alignment: .leading, spacing: 3) {
                Text(verbatim: change.sentence)
                    .font(Theme.sans(13.5))
                    .foregroundStyle(isSelected ? Color.onHighlight : Color.ink)
                    .lineLimit(3)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.top, 1)
                Text(verbatim: Formats.moment(change.commit.date))
                    .font(Theme.sans(12))
                    .foregroundStyle(isSelected ? Color.onHighlight : Color.secondaryInk)
            }
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 9)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
