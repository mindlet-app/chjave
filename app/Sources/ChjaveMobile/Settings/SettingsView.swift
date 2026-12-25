import ChjaveCore
import ChjaveKit
import SwiftUI

/// Lock, clipboard, the key, the repository, and the way out.
struct SettingsView: View {
    @Environment(PhoneVault.self) private var vault
    @AppStorage(Preferences.faceIDKey, store: Preferences.shared) private var faceID = false
    @AppStorage(Preferences.lockDelayKey) private var lockDelay = 60
    @AppStorage(Preferences.clipboardDelayKey) private var clipboardDelay = 60
    @State private var sshKey: SshKeyPair?
    /// Face ID has a passphrase to release. Read when the screen appears: it
    /// asks the keychain.
    @State private var hasPassphrase = false
    @State private var isConfirmingErase = false

    var body: some View {
        Form {
            Section {
                Toggle("Unlock with Face ID", isOn: $faceID)
                    .disabled(!hasPassphrase)
                Picker("Lock after", selection: $lockDelay) {
                    ForEach(Preferences.lockDelays, id: \.self) { seconds in
                        Text(Self.delay(seconds)).tag(seconds)
                    }
                }
                Button("Lock now", action: vault.lock)
            } header: {
                SystemLabel("Lock")
            } footer: {
                if !hasPassphrase {
                    Text("To turn Face ID on, lock, then unlock once with the passphrase from the setup.")
                }
            }

            if AppGroup.isAvailable { AutoFillSection() }

            Section {
                Picker("Clear the clipboard after", selection: $clipboardDelay) {
                    ForEach(Preferences.clipboardDelays, id: \.self) { seconds in
                        Text(Self.delay(seconds)).tag(seconds)
                    }
                }
            } header: {
                SystemLabel("Clipboard")
            } footer: {
                Text("What Chjave copies stays on this iPhone: it is never sent to your Mac by Universal Clipboard, and iOS empties it itself after the delay.")
            }

            Section {
                if let key = vault.key {
                    LabeledContent("Key") {
                        Text(verbatim: key.shortId)
                            .font(.mono(14, weight: .regular))
                    }
                    LabeledContent("Owner", value: key.userId)
                }
                if let sshKey {
                    LabeledContent("SSH key of this iPhone") {
                        Text(verbatim: sshKey.fingerprint)
                            .font(.mono(12, weight: .regular))
                            .lineLimit(1)
                            .truncationMode(.middle)
                    }
                    ShareLink("Share its public key", item: sshKey.publicKey)
                }
            } header: {
                SystemLabel("Keys")
            }

            Section {
                if let remote = vault.syncStatus?.remoteUrl {
                    LabeledContent("Remote") {
                        Text(verbatim: remote)
                            .font(.mono(12, weight: .regular))
                            .lineLimit(1)
                            .truncationMode(.middle)
                    }
                }
                if let branch = vault.syncStatus?.branch {
                    LabeledContent("Branch") {
                        Text(verbatim: branch).font(.mono(14, weight: .regular))
                    }
                }
                NavigationLink("Journal") {
                    JournalView()
                }
                Button("Sync now") { Task { await vault.synchronize() } }
                    .disabled(vault.syncActivity == .syncing)
                ForEach(vault.spaces, id: \.folder) { space in
                    if let failure = vault.activity(of: space.folder).failure {
                        VStack(alignment: .leading, spacing: 4) {
                            if vault.spaces.count > 1 {
                                SpaceRow.name(of: space.folder).font(.inter(14, weight: .semibold))
                            }
                            Text(failure)
                                .font(.inter(14))
                                .foregroundStyle(.danger)
                        }
                    }
                }
            } header: {
                SystemLabel("Repository")
            }

            Section {
                Button("Erase the vault from this iPhone", role: .destructive) {
                    isConfirmingErase = true
                }
                // On the button: the question opens from where it is shown.
                .confirmationDialog("Erase the vault from this iPhone?", isPresented: $isConfirmingErase, titleVisibility: .visible) {
                    Button("Erase, keep the access to the repository", role: .destructive) { vault.erase(keepingAccess: true) }
                    Button("Erase everything", role: .destructive) { vault.erase(keepingAccess: false) }
                } message: {
                    Text("Unsent changes are lost. The repository and your Mac keep everything else.")
                }
            }

            Section {
                LabeledContent("Version", value: Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "")
                LabeledContent("Core", value: coreVersion())
            } footer: {
                Text(verbatim: "© 2026 SAS Mindlet · GPL-3.0")
            }
        }
        .font(.inter(17))
        .scrollContentBackground(.hidden)
        .background(Color.paper)
        .navigationTitle("Settings")
        .navigationBarTitleDisplayMode(.inline)
        .onAppear {
            hasPassphrase = Keychain.contains(.passphrase)
            if sshKey == nil, let key = try? Keychain.text(.sshKey) {
                sshKey = try? sshPublicKey(privateKey: key)
            }
        }
    }

    static func delay(_ seconds: Int) -> LocalizedStringKey {
        switch seconds {
        case 0: "Immediately"
        case ..<60: "\(seconds) seconds"
        default: "\(seconds / 60) min"
        }
    }
}
