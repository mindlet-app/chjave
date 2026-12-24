import ChjaveCore
import SwiftUI

/// Everything an account holds, on one screen: password, username, address,
/// 2FA code, notes. Each line copies with one touch; the two most frequent
/// copies sit under the thumb.
struct EntryDetailView: View {
    @Environment(VaultModel.self) private var vault
    @Environment(\.dismiss) private var dismiss
    /// Where the entry is: it changes when the entry is renamed or moved.
    @State private var path: String

    @State private var secret: SecretData?
    @State private var failure: String?
    @State private var isRevealed = false
    @State private var isEditing = false

    init(path: String) {
        _path = State(initialValue: path)
    }

    var body: some View {
        Group {
            if let secret {
                fields(secret)
            } else if let failure {
                ContentUnavailableView {
                    Label("Cannot open this entry", image: "Icons/warn")
                } description: {
                    Text(failure)
                }
            } else {
                ProgressView()
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .background(Color.paper)
        .navigationTitle(Text(verbatim: name))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .principal) {
                VStack(spacing: 1) {
                    if !folder.isEmpty {
                        SystemLabel(verbatim: folder)
                    }
                    Text(verbatim: name)
                        .font(.inter(17, weight: .semibold, relativeTo: .headline))
                        .foregroundStyle(.ink)
                }
            }
            if secret != nil {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Edit") { isEditing = true }
                }
            }
        }
        .sheet(isPresented: $isEditing) {
            if let secret {
                EntryEditor(mode: .edit(path: path, secret: secret)) { newPath in
                    guard !newPath.isEmpty else {
                        dismiss()
                        return
                    }
                    path = newPath
                    Task { await load() }
                }
            }
        }
        .safeAreaInset(edge: .bottom) {
            if let secret {
                actions(secret)
            }
        }
        .task { await load() }
    }

    private func load() async {
        do {
            secret = try await vault.read(path)
            failure = nil
        } catch VaultError.KeyMissing where vault.waitingKey(in: vault.space(of: folder)) != nil {
            failure = String(localized: "Someone in the space has to check your key first: call them.")
        } catch {
            failure = describe(error)
        }
    }

    // MARK: Fields

    private func fields(_ secret: SecretData) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                FieldRow(label: "Password") {
                    Text(verbatim: isRevealed ? secret.password : String(repeating: "•", count: min(max(secret.password.count, 8), 20)))
                        .font(.mono(17, weight: .regular, relativeTo: .body))
                        .foregroundStyle(.ink)
                        .textSelection(.enabled)
                        .privacySensitive()
                } trailing: {
                    IconButton(icon: isRevealed ? .Icons.eyeoff : .Icons.eye, label: isRevealed ? "Hide the password" : "Reveal the password", bordered: false) {
                        isRevealed.toggle()
                    }
                    IconButton(icon: .Icons.copy, label: "Copy the password", bordered: false) {
                        vault.copy(secret.password, as: .password, of: path)
                    }
                }
                if let username = secret.username, !username.isEmpty {
                    FieldRow(label: "Username") {
                        Text(verbatim: username)
                            .font(.inter(17))
                            .foregroundStyle(.ink)
                            .textSelection(.enabled)
                    } trailing: {
                        IconButton(icon: .Icons.copy, label: "Copy the username", bordered: false) {
                            vault.copy(username, as: .username, of: path)
                        }
                    }
                }
                if let url = secret.url, !url.isEmpty {
                    FieldRow(label: "Address") {
                        Text(verbatim: url)
                            .font(.inter(17))
                            .foregroundStyle(.ink)
                            .lineLimit(2)
                    } trailing: {
                        if let link = Self.link(url) {
                            Link(destination: link) {
                                Icon(.Icons.ext)
                                    .foregroundStyle(.ink)
                                    .frame(width: 44, height: 44)
                            }
                            .accessibilityLabel(Text("Open the site"))
                        }
                        IconButton(icon: .Icons.copy, label: "Copy the address", bordered: false) {
                            vault.copy(url, as: .address, of: path)
                        }
                    }
                }
                if let uri = secret.otpUri {
                    OtpField(uri: uri, path: path)
                }
                if !secret.notes.isEmpty {
                    FieldRow(label: "Notes") {
                        Text(verbatim: secret.notes)
                            .font(.inter(16))
                            .foregroundStyle(.ink)
                            .textSelection(.enabled)
                    }
                }
                NavigationLink(value: Route.history(path)) {
                    HStack(spacing: 12) {
                        Icon(.Icons.history)
                        Text("History")
                            .font(.inter(17))
                        Spacer()
                        Icon(.Icons.right, size: 14)
                            .foregroundStyle(.tertiaryInk)
                    }
                    .foregroundStyle(.ink)
                    .padding(.horizontal, 20)
                    .frame(minHeight: 52)
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
                Rule()
                HStack {
                    SystemLabel(verbatim: "\(path).gpg", color: .tertiaryInk)
                    Spacer()
                }
                .padding(.horizontal, 20)
                .padding(.vertical, 16)
            }
        }
    }

    private func actions(_ secret: SecretData) -> some View {
        HStack(spacing: 8) {
            Button("Copy the password") {
                vault.copy(secret.password, as: .password, of: path)
            }
            .buttonStyle(.chjave)
            if let uri = secret.otpUri {
                Button("2FA code") {
                    if let code = try? otpCode(uri: uri, unixSeconds: VaultModel.now) {
                        vault.copy(code.code, as: .code, of: path)
                    }
                }
                .buttonStyle(.chjave(.secondary))
                .frame(maxWidth: 130)
            }
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 12)
        .background(Color.paper)
        .overlay(alignment: .top) { Rule() }
    }

    private var name: String {
        path.split(separator: "/").last.map(String.init) ?? path
    }

    private var folder: String {
        guard let slash = path.lastIndex(of: "/") else { return "" }
        return String(path[..<slash])
    }

    /// "github.com" opens as "https://github.com".
    static func link(_ address: String) -> URL? {
        let trimmed = address.trimmingCharacters(in: .whitespaces)
        if trimmed.contains("://") { return URL(string: trimmed) }
        return URL(string: "https://\(trimmed)")
    }
}
