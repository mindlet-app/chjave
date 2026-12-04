import SwiftUI

/// The content of the main window. It only decides which of the four faces
/// to show; each one is its own view.
struct ManagerView: View {
    let model: ManagerModel

    var body: some View {
        VStack(spacing: 0) {
            // The line under the title bar, which macOS no longer draws.
            Rule()
            switch model.screen {
            case .loading: Color.paper
            case .setup: SetupView(model: model.setup)
            case .locked: LockedView(model: model)
            case .main: MainView(model: model)
            }
        }
        .frame(minWidth: 1040, minHeight: 640)
        .background(Color.paper)
        // The model keeps its own list: it follows the vault's.
        .onChange(of: model.vault.entries, initial: true) { model.entriesChanged() }
        .onChange(of: model.screen) { model.screenChanged() }
    }
}

/// The store, in three columns: where you are, what is there, everything
/// about one entry. A footer says what the keyboard does right now.
struct MainView: View {
    let model: ManagerModel

    var body: some View {
        HStack(spacing: 0) {
            SidebarView(model: model)
            VStack(spacing: 0) {
                if model.section == .sync {
                    SyncView(model: model)
                } else {
                    HStack(spacing: 0) {
                        EntryListView(model: model)
                        if let form = model.form {
                            EditView(model: model, form: form)
                        } else {
                            DetailView(model: model)
                        }
                    }
                }
                FooterView(model: model)
            }
        }
        // Under a sheet the window is only a backdrop.
        .allowsHitTesting(model.sheet == nil)
        .accessibilityHidden(model.sheet != nil)
        .overlay {
            if let sheet = model.sheet {
                ZStack(alignment: .top) {
                    backdrop
                    switch sheet {
                    case .new(let new): NewEntrySheet(model: model, new: new).padding(.top, 62)
                    case .delete(let entry): DeleteSheet(model: model, entry: entry).padding(.top, 150)
                    }
                }
            }
        }
    }

    private var backdrop: some View {
        Color.scrim.opacity(0.28)
            .contentShape(Rectangle())
            .onTapGesture { model.closeSheet() }
    }
}

/// The footer of the main view: the keys that work here and now. After a
/// copy it turns into the confirmation, until the clipboard is cleared.
struct FooterView: View {
    let model: ManagerModel

    var body: some View {
        if let banner = model.services.clipboard.banner, model.form == nil {
            CopiedFooter(clipboard: model.services.clipboard, banner: banner)
        } else {
            HStack(spacing: 16) {
                hints
                Spacer(minLength: 16)
                if model.detail.state == .loading || model.isLoadingCodes {
                    SystemLabel(.panelWorking, color: .ink)
                } else if model.form == nil {
                    KeyHint(key: "⌥ " + String(localized: .keySpace).uppercased(), action: .footerQuickSearch)
                }
            }
            .padding(.leading, 16)
            .padding(.trailing, 12)
            .frame(height: 35)
            .background(Color.surface)
            .overlay(alignment: .top) { Rule() }
        }
    }

    @ViewBuilder
    private var hints: some View {
        if model.form != nil {
            KeyHint(key: "⇥", action: .footerNextField)
            KeyHintButton(key: "⌘G", label: .footerGenerate) { model.form?.generate() }
            KeyHintButton(key: "⌘R", label: model.form?.isRevealed == true ? .detailHide : .footerReveal) {
                model.form?.isRevealed.toggle()
            }
            KeyHintButton(key: "⌘↵", label: .footerSave) { model.save() }
            KeyHintButton(key: "ESC", label: .footerCancel) { model.cancelEdit() }
        } else if model.section == .sync {
            KeyHint(key: "↑↓", action: .footerBrowse)
            KeyHintButton(key: "↵", label: .footerOpenEntry) { model.openJournalSelection() }
            if model.vault.syncBadge != .localOnly {
                KeyHintButton(key: "⌘S", label: isOffline ? .footerRetry : .footerSync) { model.synchronize() }
            }
        } else if let entry = model.selectedEntry {
            KeyHint(key: "↑↓", action: .footerBrowse)
            if model.section == .otp {
                KeyHintButton(key: "⌘↵", label: .footerCopyCode) { model.copyCode() }
                KeyHintButton(key: "↵", label: .footerPassword) { model.copyPassword() }
            } else {
                KeyHintButton(key: "↵", label: .footerPassword) { model.copyPassword() }
                if entry.hasOtp == true { KeyHintButton(key: "⌘↵", label: .footerOtp) { model.copyCode() } }
            }
            KeyHintButton(key: "⌘E", label: .footerEdit) { model.beginEdit() }
            KeyHintButton(key: "⌘⌫", label: .footerDelete) { model.askDelete() }
        } else {
            KeyHintButton(key: "⌘N", label: .menuNew) { model.newEntry() }
        }
    }

    private var isOffline: Bool {
        if case .offline = model.vault.syncBadge { true } else { false }
    }
}

/// The footer after a copy: what is in the clipboard, where it comes from,
/// and how long it stays. Inverse contrast, like the banner outside.
private struct CopiedFooter: View {
    let clipboard: ClipboardModel
    let banner: ClipboardModel.Banner
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        // Redrawn ten times a second: the bar empties smoothly.
        TimelineView(.periodic(from: .now, by: 0.1)) { timeline in
            VStack(spacing: 0) {
                HStack(spacing: 10) {
                    Rectangle().fill(Color.highlight).frame(width: 10, height: 10)
                    SystemLabel(title, color: .onInverse)
                    Text(detail(now: timeline.date))
                        .font(Theme.sans(12.5))
                        .foregroundStyle(Color.onInverseSecondary)
                        .lineLimit(1)
                        .truncationMode(.middle)
                        .monospacedDigit()
                    Spacer(minLength: 10)
                    if expiresAt != nil {
                        Button {
                            clipboard.clearIfOurs()
                        } label: {
                            HStack(spacing: 6) {
                                KeyCap(key: "⌘⇧⌫", color: .onInverse)
                                SystemLabel(.footerClearNow, color: .onInverseSecondary)
                            }
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(PressedStyle())
                    }
                }
                .padding(.leading, 16)
                .padding(.trailing, 12)
                .frame(height: 33)
                ProgressBar(
                    fraction: fraction(now: timeline.date), color: colorScheme == .dark ? .onInverse : .highlight,
                    track: .onInverseSecondary, height: 3)
            }
            .background(Color.inverse)
        }
    }

    private var copy: ClipboardModel.Copy? {
        if case .copied(let copy) = banner { copy } else { nil }
    }

    private var expiresAt: Date? { copy?.expiresAt }

    private var title: LocalizedStringResource {
        switch copy?.kind {
        case .password: .toastPasswordTitle
        case .otp: .toastOtpTitle
        case .username: .toastUsernameTitle
        case nil: .toastClearedTitle
        }
    }

    private func detail(now: Date) -> LocalizedStringResource {
        guard let copy else { return .toastClearedDetail }
        let seconds = max(Int((copy.expiresAt?.timeIntervalSince(now) ?? 0).rounded(.up)), 0)
        return switch copy.kind {
        case .password: .footerCopiedPassword(path: copy.entryPath, seconds: seconds)
        case .otp: .toastOtpDetail(path: copy.entryPath, seconds: seconds)
        case .username: .toastPlainDetail(path: copy.entryPath, value: copy.visibleValue ?? "")
        }
    }

    private func fraction(now: Date) -> Double {
        guard let copy else { return 0 }
        guard let expiresAt = copy.expiresAt else { return 1 }
        let total = expiresAt.timeIntervalSince(copy.copiedAt)
        return total > 0 ? expiresAt.timeIntervalSince(now) / total : 0
    }
}
