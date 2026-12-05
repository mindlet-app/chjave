import ChjaveCore
import SwiftUI

/// The sheet for a new entry. On the left what the person types, on the
/// right what Chjave offers: a password, already generated.
struct NewEntrySheet: View {
    let model: ManagerModel
    @Bindable var new: NewEntryModel
    @FocusState private var focus: Input?
    /// The caret of the name field.
    @State private var caret: TextSelection?

    typealias Input = NewEntryModel.Input

    var body: some View {
        SheetFrame(kicker: .newKicker, title: Text(.newTitle), width: 820) {
            HStack(alignment: .top, spacing: 24) {
                left
                GeneratorView(generator: new.generator, focus: $focus)
            }
            if let failure = new.failure { Banner(failure) }
        } info: {
            if !new.readers.isEmpty {
                HStack(spacing: 8) {
                    SystemLabel(.detailReaders)
                    HStack(spacing: 4) {
                        ForEach(new.readers, id: \.fingerprint) { reader in
                            Avatar(name: reader.userId, solid: isOwn(reader))
                                .help(reader.userId.isEmpty ? reader.fingerprint : reader.userId)
                        }
                    }
                }
            }
        } buttons: {
            ActionButton(title: .editCancel, kind: .secondary, key: "ESC") { model.closeSheet() }
            ActionButton(
                title: new.trimmedPath.isEmpty ? .newCreateEmpty : .newCreate(path: new.trimmedPath), key: "⌘↵"
            ) { model.create() }
            .disabled(!new.canCreate || new.isSaving)
        }
        .onAppear { focusName() }
        // The model decides the order of the fields; a click is told back.
        .onChange(of: new.focus) { focus = new.focus }
        .onChange(of: focus) { new.focus = focus }
        // The folder decides who can read: look again when it changes.
        .task(id: new.folder) { await model.loadReaders(for: new) }
    }

    private var left: some View {
        VStack(alignment: .leading, spacing: 12) {
            Field(
                .newName, text: $new.path, prompt: String(localized: .newNamePrompt), mono: true, selection: $caret,
                id: Input.path, focus: $focus)
            if !new.folders.isEmpty {
                // Wraps to more lines when there are many folders.
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 6) { chips(limit: nil) }
                    HStack(spacing: 6) { chips(limit: 3) }
                }
            }
            Text(.newNameHelp)
                .font(Theme.sans(12))
                .foregroundStyle(Color.secondaryInk)
                .lineSpacing(2)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.bottom, 2)
            Field(.detailUsername, text: $new.username, id: Input.username, focus: $focus)
            Field(.detailUrl, text: $new.url, prompt: "https://…", id: Input.url, focus: $focus)
            Field(
                .newOtp, text: $new.otpUri, prompt: "otpauth://totp/…", mono: true,
                error: new.otpIsInvalid ? .editOtpInvalid : nil, id: Input.otp, focus: $focus)
            // `↵` goes to the next line here; `⌘↵` still creates the entry.
            TextArea(label: .detailNotes, text: $new.notes, lines: 3, id: Input.notes, focus: $focus)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// The folders that exist, one click each. The chosen one is filled.
    @ViewBuilder
    private func chips(limit: Int?) -> some View {
        SystemLabel(.newFolders)
        ForEach(limit.map { Array(new.folders.prefix($0)) } ?? new.folders, id: \.self) { folder in
            let isOn = new.folder == folder
            Button {
                new.place(in: folder)
                focusName()
            } label: {
                Text(verbatim: folder + " /")
                    .font(Theme.mono(10))
                    .textCase(.uppercase)
                    .kerning(0.6)
                    .lineLimit(1)
                    .foregroundStyle(isOn ? Color.onInverse : Color.ink)
                    .padding(.horizontal, 6)
                    .padding(.vertical, 2)
                    .background(isOn ? Color.inverse : Color.clear)
                    .border(Color.ink, width: 1)
                    .contentShape(Rectangle())
            }
            .buttonStyle(PressedStyle())
            .accessibilityAddTraits(isOn ? .isSelected : [])
        }
    }

    /// Puts the keyboard in the name, after the folder. macOS selects the
    /// whole text of a field focused by code: one key would erase the folder.
    private func focusName() {
        new.focus = .path
        focus = .path
        Task { caret = TextSelection(insertionPoint: new.path.endIndex) }
    }

    private func isOwn(_ reader: KeyInfo) -> Bool {
        model.setup.health?.secretKeys.contains { $0.fingerprint == reader.fingerprint } ?? false
    }
}

/// The password generator: the password, how strong it is, and the recipe.
struct GeneratorView: View {
    @Bindable var generator: GeneratorModel
    var focus: FocusState<NewEntryModel.Input?>.Binding

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            SystemLabel(generator.isGenerated ? .generatorGenerated : .generatorTyped)
            HStack(spacing: 8) {
                // It can be typed over: the account may already exist.
                TextField(text: Binding(get: { generator.password }, set: { generator.type($0) })) {
                    Text(.detailPassword)
                }
                .textFieldStyle(.plain)
                .font(Theme.mono(15))
                .foregroundStyle(Color.ink)
                .tint(Color.ink)
                .autocorrectionDisabled()
                .focused(focus, equals: .password)
                .frame(height: 22)
                RowAction(label: .generatorAnother, key: "⌘G") { generator.regenerate() }
            }
            .padding(.leading, 12)
            .padding(.trailing, 10)
            .padding(.vertical, 10)
            .background(Color.paper)
            .border(Color.ink, width: focus.wrappedValue == .password ? 2 : 1)

            StrengthMeter(strength: generator.strength, bits: generator.entropyBits)
            Text(sentence)
                .font(Theme.sans(12))
                .foregroundStyle(Color.secondaryInk)
                .lineSpacing(2)
                .fixedSize(horizontal: false, vertical: true)
                .frame(minHeight: 34, alignment: .top)
                .padding(.bottom, 2)

            Segmented(options: [(.random, .generatorRandom), (.pin, .generatorPin)], selection: $generator.kind)
            HStack(spacing: 10) {
                SystemLabel(.generatorLength)
                LineSlider(value: $generator.length, range: generator.lengthRange, label: .generatorLength)
                Text(verbatim: "\(generator.length)")
                    .font(Theme.mono(13))
                    .monospacedDigit()
                    .foregroundStyle(Color.ink)
                    .frame(width: 20, alignment: .trailing)
                KeyCap(key: "⌘− ⌘+", color: .secondaryInk)
            }
            if generator.kind == .random {
                Checkbox(isOn: $generator.digits, label: .generatorDigits, hint: "0-9")
                Checkbox(isOn: $generator.symbols, label: .generatorSymbols, hint: "!@#-")
                Checkbox(isOn: $generator.avoidLookalikes, label: .generatorLookalikes, hint: "0 O l 1")
            }
        }
        .padding(16)
        .frame(width: 332)
        .background(Color.surface)
        .border(Color.hairline, width: 1)
    }

    /// The strength in plain words. Exact for a generated password; a typed
    /// one only gets an estimate, and says so.
    private var sentence: LocalizedStringResource {
        guard generator.isGenerated else { return .strengthTypedDetail }
        return switch generator.strength {
        case .weak: .strengthWeakDetail
        case .fair: .strengthFairDetail
        case .strong: .strengthStrongDetail
        case .veryStrong: .strengthVeryStrongDetail
        }
    }
}
