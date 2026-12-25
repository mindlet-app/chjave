import ChjaveCore
import ChjaveKit
import SwiftUI

/// Creating and editing an entry: one form, the fields in the order they
/// come to hand. Changing the folder or the name moves the entry. Saving is
/// a commit, sent at once.
struct EntryEditor: View {
    enum Mode {
        case new(folder: String)
        case edit(path: String, secret: SecretData)
    }

    private enum Focus: Hashable {
        case name, username, password, url, notes
    }

    @Environment(PhoneVault.self) private var vault
    @Environment(\.dismiss) private var dismiss

    let mode: Mode
    /// Where the entry is once saved.
    var onSave: (String) -> Void = { _ in }

    @State private var draft: EntryDraft
    @State private var original: EntryDraft
    @State private var isRevealed = false
    @State private var isGenerating = false
    @State private var isAddingCode = false
    @State private var isNamingFolder = false
    @State private var newFolder = ""
    @State private var isConfirmingDelete = false
    /// Those of the store, read when the form opens.
    @State private var folders: [String] = []
    @State private var saving = Work()
    @FocusState private var focus: Focus?

    init(mode: Mode, onSave: @escaping (String) -> Void = { _ in }) {
        self.mode = mode
        self.onSave = onSave
        let draft: EntryDraft = switch mode {
        case .new(let folder): EntryDraft(folder: folder)
        case .edit(let path, let secret): EntryDraft(path: path, secret: secret)
        }
        _draft = State(initialValue: draft)
        _original = State(initialValue: draft)
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    place
                    EditBox(label: "Username", isFocused: focus == .username) {
                        TextField("Email or login", text: $draft.fields.username)
                            .keyboardType(.emailAddress)
                            .focused($focus, equals: .username)
                            .submitLabel(.next)
                            .onSubmit { focus = .password }
                    }
                    password
                    EditBox(label: "Address", isFocused: focus == .url) {
                        TextField("example.com", text: $draft.fields.url)
                            .keyboardType(.URL)
                            .focused($focus, equals: .url)
                    }
                    otp
                    EditBox(label: "Notes", isFocused: focus == .notes) {
                        TextField("Recovery codes, answers…", text: $draft.fields.notes, axis: .vertical)
                            .lineLimit(2...8)
                            .focused($focus, equals: .notes)
                            .padding(.vertical, 12)
                    }
                    Notice(text: String(localized: "The name “\(draft.isNamed ? draft.path : "…")” is visible in the Git repository. Everything else is encrypted."))
                    if case .edit(let path, _) = mode {
                        Button(role: .destructive) {
                            isConfirmingDelete = true
                        } label: {
                            Label {
                                Text("Delete the entry")
                            } icon: {
                                Icon(.Icons.trash)
                            }
                        }
                        .buttonStyle(.chjave(.danger))
                        .padding(.top, 12)
                        .confirmationDialog(
                            Text("Delete \(path)?"),
                            isPresented: $isConfirmingDelete,
                            titleVisibility: .visible
                        ) {
                            Button("Delete the entry", role: .destructive) {
                                Task { await delete(path) }
                            }
                        } message: {
                            Text("It disappears from this iPhone, then from your Mac and the other devices at the next sync. Its 2FA code goes with it: check that you have the recovery codes. It stays in the Git history.")
                        }
                    }
                }
                .font(.inter(17))
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .padding(20)
            }
            .scrollDismissesKeyboard(.interactively)
            .background(Color.paper)
            .navigationTitle(isNew ? Text("New entry") : Text("Edit"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel", role: .cancel) { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    if saving.isRunning {
                        ProgressView()
                    } else {
                        Button("Save") { Task { await save() } }
                            .disabled(!canSave)
                    }
                }
            }
            .sheet(isPresented: $isGenerating) {
                GeneratorSheet { password in
                    draft.fields.password = password
                    isRevealed = true
                }
            }
            .sheet(isPresented: $isAddingCode) {
                OtpSheet(destination: draft.isNamed ? draft.path : nil, site: draft.name) { uri in
                    draft.fields.otp = uri
                }
            }
            .alert("New folder", isPresented: $isNamingFolder) {
                TextField("Folder", text: $newFolder)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                Button("Cancel", role: .cancel) {}
                Button("OK") { draft.folder = newFolder }
            } message: {
                Text("A folder is a directory of your repository, created with its first entry.")
            }
            .failureAlert("Not saved", saving)
            .interactiveDismissDisabled(draft != original)
            .onAppear {
                folders = vault.folders
                if isNew { focus = .name }
            }
        }
    }

    // MARK: Parts

    /// The folder, chosen among those of the store, and the name, typed.
    private var place: some View {
        HStack(alignment: .bottom, spacing: 10) {
            VStack(alignment: .leading, spacing: 8) {
                SystemLabel("Folder")
                Menu {
                    // Inline, the picker ticks the folder the entry is in.
                    Picker("Folder", selection: $draft.folder) {
                        Text("No folder").tag("")
                        ForEach(folderChoices, id: \.self) { folder in
                            Text(verbatim: folder).tag(folder)
                        }
                    }
                    .pickerStyle(.inline)
                    Divider()
                    Button("New folder…", image: .Icons.plus) {
                        newFolder = ""
                        isNamingFolder = true
                    }
                } label: {
                    HStack(spacing: 6) {
                        Text(verbatim: draft.folder.isEmpty ? "—" : draft.folder)
                            .lineLimit(1)
                            .truncationMode(.head)
                        Spacer(minLength: 4)
                        Icon(.Icons.down, size: 14)
                    }
                    .foregroundStyle(.ink)
                    .padding(.horizontal, 12)
                    .frame(height: 48)
                    .background(Color.surface)
                    .border(Color.hairline, width: 1)
                }
                .accessibilityLabel(Text("Folder"))
                .accessibilityValue(Text(verbatim: draft.folder))
            }
            .frame(maxWidth: 150)
            EditBox(label: "Name", isFocused: focus == .name) {
                TextField("github", text: $draft.name)
                    .focused($focus, equals: .name)
                    .submitLabel(.next)
                    .onSubmit { focus = .username }
            }
        }
    }

    private var password: some View {
        VStack(alignment: .leading, spacing: 6) {
            EditBox(label: "Password", isFocused: focus == .password) {
                HStack(spacing: 4) {
                    Group {
                        if isRevealed {
                            TextField("Password", text: $draft.fields.password)
                        } else {
                            SecureField("Password", text: $draft.fields.password)
                        }
                    }
                    .font(.mono(16, weight: .regular, relativeTo: .body))
                    .focused($focus, equals: .password)
                    .privacySensitive()
                    IconButton(icon: isRevealed ? .Icons.eyeoff : .Icons.eye, label: isRevealed ? "Hide the password" : "Reveal the password") {
                        isRevealed.toggle()
                    }
                    Button {
                        isGenerating = true
                    } label: {
                        Label {
                            Text("Generate")
                        } icon: {
                            Icon(.Icons.bolt, size: 14)
                        }
                        .font(.inter(15, weight: .medium))
                        .foregroundStyle(.ink)
                        .padding(.horizontal, 10)
                        .frame(height: 36)
                        .border(Color.ink, width: 1)
                    }
                    .buttonStyle(.plain)
                }
            }
            if !draft.fields.password.isEmpty {
                StrengthLine(password: draft.fields.password)
            }
        }
    }

    @ViewBuilder
    private var otp: some View {
        if let address = draft.fields.otp.nonBlank {
            EditBox(label: "2FA code") {
                HStack(spacing: 8) {
                    Text(verbatim: EntryField.otpName(address))
                        .lineLimit(1)
                    Tag(text: "TOTP")
                    Spacer(minLength: 4)
                    Button("Replace") { isAddingCode = true }
                        .font(.inter(15, weight: .medium))
                        .foregroundStyle(.ink)
                    IconButton(icon: .Icons.x, label: "Remove the 2FA code") {
                        draft.fields.otp = ""
                    }
                }
            }
        } else {
            Button {
                isAddingCode = true
            } label: {
                Label {
                    Text("Add a 2FA code")
                } icon: {
                    Icon(.Icons.scan)
                }
            }
            .buttonStyle(.chjave(.secondary))
        }
    }

    // MARK: Saving

    private var isNew: Bool {
        if case .new = mode { true } else { false }
    }

    /// The store's folders, and the one just named with « New folder… »,
    /// which exists only once the entry is saved.
    private var folderChoices: [String] {
        guard !draft.folder.isEmpty, !folders.contains(draft.folder) else { return folders }
        return FolderTree.sorted(folders + [draft.folder])
    }

    private var canSave: Bool {
        draft.isNamed && !draft.fields.password.isEmpty && (isNew || draft != original)
    }

    private func save() async {
        focus = nil
        let target = draft.path
        let isSaved = await saving.completes {
            switch mode {
            case .new: try await vault.add(target, draft.secret)
            case .edit(let path, _): try await vault.update(path, draft.secret, movingTo: target)
            }
        }
        guard isSaved else { return }
        onSave(target)
        dismiss()
    }

    private func delete(_ path: String) async {
        guard await saving.completes({ try await vault.remove(path) }) else { return }
        onSave("")
        dismiss()
    }
}

/// How hard a password is to guess, in bits: the figure, not only a word.
struct StrengthLine: View {
    private let strength: Strength
    private let bits: Int

    /// Of a password that was typed: an estimate.
    init(password: String) {
        let estimate = estimateStrength(password: password)
        strength = estimate.strength
        bits = Int(estimate.entropyBits)
    }

    /// Of a password made here: exact.
    init(_ made: GeneratedPassword) {
        strength = made.strength
        bits = Int(made.entropyBits)
    }

    var body: some View {
        HStack(spacing: 8) {
            HStack(spacing: 3) {
                ForEach(0..<4, id: \.self) { index in
                    Rectangle()
                        .fill(index < level ? Color.ink : .hairline)
                        .frame(width: 22, height: 3)
                }
            }
            .accessibilityHidden(true)
            SystemLabel("\(word) · \(bits) bits")
        }
    }

    private var level: Int {
        switch strength {
        case .weak: 1
        case .fair: 2
        case .strong: 3
        case .veryStrong: 4
        }
    }

    private var word: String {
        switch strength {
        case .weak: String(localized: "Weak")
        case .fair: String(localized: "Fair")
        case .strong: String(localized: "Strong")
        case .veryStrong: String(localized: "Very strong")
        }
    }
}
