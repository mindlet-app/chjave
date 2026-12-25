import ChjaveCore
import ChjaveKit
import SwiftUI

/// A folder shown for itself: what it holds, then who can decrypt its
/// entries, and what that means with `pass`, limits included.
struct FolderView: View {
    let model: ManagerModel
    let folder: FolderModel

    var body: some View {
        ScrollViewReader { column($0) }
            // Opened, renamed, received: what the folder holds is read again.
            .onChange(of: model.vault.entries) { Task { await folder.overview.load() } }
            .onChange(of: model.vault.syncStatus?.lastSync) { Task { await folder.overview.load() } }
    }

    /// Marks the very top of what scrolls.
    private static let top = "folder.top"

    private func column(_ scroll: ScrollViewProxy) -> some View {
        VStack(spacing: 0) {
            DetailHead(kicker: kicker, title: ManagerModel.title(of: folder.folder)) {
                if !folder.folder.isEmpty {
                    ActionButton(title: .folderMove, kind: .secondary, size: .small, key: "⌘E") { model.openMoveFolder() }
                    if folder.canBecomeSpace {
                        ActionButton(title: .spaceMake, kind: .secondary, size: .small, key: "⌘⇧E") { model.openAddSpace(.share) }
                    } else if folder.canAddPerson {
                        ActionButton(
                            title: folder.repository == nil ? .shareAddPerson : .spaceInvite, kind: .secondary, size: .small, key: "⌘⇧A"
                        ) { model.openAddPerson() }
                    }
                }
            }
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    Color.clear.frame(height: 0).id(Self.top)
                    if let failure = folder.failure {
                        Banner(failure).padding(.bottom, 16)
                    }
                    if folder.isSpace {
                        SpaceKeysView(model: model, folder: folder)
                    }
                    if folder.missingKeys > 0, folder.keys?.toCheck.isEmpty != false {
                        Banner(text: Text(.shareMissingKeys(count: folder.missingKeys)), kind: .warning)
                            .padding(.bottom, 16)
                    }
                    FolderOverviewView(model: model, folder: folder)
                    if let sharing = folder.sharing {
                        HStack {
                            SystemLabel(
                                verbatim: String(localized: .shareCanDecrypt(count: folder.entryCount)) + " · "
                                    + String(localized: .sharePeople(count: sharing.people.count)), color: .ink)
                            Spacer(minLength: 0)
                        }
                        .padding(.bottom, 7)
                        Rule(strong: true)
                        ForEach(Array(sharing.people.enumerated()), id: \.offset) { index, person in
                            PersonRow(
                                person: person, name: folder.name(of: person), isSelected: folder.selectedLine == .person(index),
                                remove: !folder.canRemove(person) ? nil : {
                                    folder.select(.person(index))
                                    model.askRemovePerson()
                                }
                            )
                            .contentShape(Rectangle())
                            .onTapGesture { folder.select(.person(index)) }
                            .id(FolderLine.person(index))
                        }
                        if !folder.hasOwnList {
                            inherited(sharing.decidedBy)
                        }
                        if folder.isSpace {
                            SpaceStateView(model: model, folder: folder)
                        }
                        meaning(sharing)
                    }
                }
                .padding(.leading, 28)
                .padding(.trailing, 24)
                .padding(.top, 20)
                .padding(.bottom, 24)
            }
            .scrollIndicators(.never)
            .onChange(of: folder.selectedLine, initial: true) { _, line in
                // The first line comes back with what stands above it.
                if line == folder.lines.first { scroll.scrollTo(Self.top) } else if let line { scroll.scrollTo(line) }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
    }

    private var kicker: Text {
        folder.isSpace || folder.folder.isEmpty
            ? Text(.spaceKicker)
            : folder.isShared
            ? Text(.shareKickerFolder) + Text(verbatim: "  ·  ") + Text(.shareShared)
            : Text(.shareKickerFolder)
    }

    /// The folder follows the list of a folder above it.
    private func inherited(_ decidedBy: String) -> some View {
        HStack(alignment: .top, spacing: 10) {
            Icon(.Icons.info, size: 14).foregroundStyle(Color.secondaryInk)
            Text(decidedBy.isEmpty ? .shareInheritedRoot : .shareInherited(folder: decidedBy + "/"))
                .font(Theme.sans(13))
                .foregroundStyle(Color.secondaryInk)
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(.top, 14)
    }

    /// Three sentences on what "shared" really means with `pass`.
    private func meaning(_ sharing: FolderSharing) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            SystemLabel(.shareMeaning)
                .padding(.top, 28)
                .padding(.bottom, 8)
            VStack(alignment: .leading, spacing: 18) {
                point(
                    .Icons.lock, title: Text(.shareMeaningKeysTitle(count: sharing.people.count)),
                    detail: Text(.shareMeaningKeysDetail(count: folder.entryCount, file: listFile(sharing))))
                point(.Icons.eye, title: Text(.shareMeaningNamesTitle), detail: Text(.shareMeaningNamesDetail))
                // A space says who reaches its repository just above.
                if !folder.isSpace {
                    point(.Icons.branch, title: Text(.shareMeaningAccessTitle), detail: Text(.shareMeaningAccessDetail))
                }
            }
            .padding(.horizontal, 20)
            .padding(.vertical, 18)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Color.surface)
            .border(Color.hairline, width: 1)
        }
    }

    /// The `.gpg-id` that decides, as a path in the store.
    private func listFile(_ sharing: FolderSharing) -> String {
        (sharing.decidedBy.isEmpty ? "" : sharing.decidedBy + "/") + ".gpg-id"
    }

    private func point(_ icon: ImageResource, title: Text, detail: Text) -> some View {
        HStack(alignment: .top, spacing: 14) {
            Icon(icon, size: 16).foregroundStyle(Color.ink).padding(.top, 1)
            VStack(alignment: .leading, spacing: 3) {
                title.font(Theme.sans(14.5, weight: .semibold)).foregroundStyle(Color.ink)
                detail.font(Theme.sans(13.5)).foregroundStyle(Color.secondaryInk)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}

/// One person of a folder: their key, and whether it was checked.
private struct PersonRow: View {
    let person: Person
    let name: String
    let isSelected: Bool
    /// nil when there is nothing to take away.
    let remove: (() -> Void)?

    var body: some View {
        let ink = isSelected ? Color.onHighlight : Color.ink
        let quiet = isSelected ? Color.onHighlight : Color.secondaryInk
        VStack(spacing: 0) {
            HStack(spacing: 14) {
                Avatar(name: name, size: 34, solid: person.isMine, onSelection: isSelected)
                VStack(alignment: .leading, spacing: 3) {
                    HStack(spacing: 8) {
                        Text(verbatim: name)
                            .font(Theme.sans(15, weight: .semibold))
                            .foregroundStyle(ink)
                            .lineLimit(1)
                        if person.isMine { Tag(text: .shareYou, color: isSelected ? .onHighlight : nil) }
                    }
                    Text(verbatim: String(localized: .shareKeyShort) + " " + Fingerprint.short(person.key?.fingerprint ?? person.recipient))
                        .font(Theme.mono(12, weight: .regular))
                        .foregroundStyle(quiet)
                }
                Spacer(minLength: 12)
                VStack(alignment: .trailing, spacing: 3) {
                    HStack(spacing: 6) {
                        if checked { Icon(.Icons.check, size: 12).foregroundStyle(ink) }
                        if !checked { Rectangle().fill(Color.warning).frame(width: 8, height: 8) }
                        SystemLabel(verbatim: status, color: ink)
                    }
                    SystemLabel(verbatim: keyLine, color: quiet)
                }
                if let remove {
                    Button(action: remove) {
                        HStack(spacing: 6) {
                            SystemLabel(.shareRemove, color: ink)
                            KeyCap(key: "⌘⌫", color: ink)
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(PressedStyle())
                    .opacity(isSelected ? 1 : 0.55)
                    .padding(.leading, 10)
                }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 12)
            .background(isSelected ? Color.highlight : Color.clear)
            Rule()
        }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }

    private var checked: Bool { person.isMine || person.certified != nil }

    private var status: String {
        if person.isMine { return String(localized: .shareYourKey) }
        if person.key == nil { return String(localized: .shareUnknownKey) }
        if let certified = person.certified { return String(localized: .shareCheckedOn(day: Formats.shortDay(certified))) }
        return String(localized: .shareNotChecked)
    }

    /// "ED25519 · NO EXPIRY".
    private var keyLine: String {
        guard let key = person.key else { return String(localized: .shareNotInGpg) }
        let parts = [key.algorithm.isEmpty ? nil : key.algorithm, Formats.expiry(of: key)].compactMap(\.self)
        return parts.joined(separator: " · ")
    }
}
