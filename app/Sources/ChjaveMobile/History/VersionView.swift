import ChjaveCore
import SwiftUI

/// One version of an entry: its fields, what changed since, its password
/// masked until asked. The real use is "the site refused the new one, I
/// need the old one, now": copying it is one touch.
struct VersionView: View {
    @Environment(VaultModel.self) private var vault
    @Environment(\.dismiss) private var dismiss
    let route: VersionRoute

    @State private var old: SecretData?
    @State private var current: SecretData?
    @State private var failure: String?
    @State private var isRevealed = false
    @State private var isRestoring = false

    var body: some View {
        Group {
            if let old {
                content(old)
            } else if let failure {
                ContentUnavailableView {
                    Label("Cannot read this version", image: "Icons/warn")
                } description: {
                    Text(failure)
                }
            } else {
                ProgressView()
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .background(Color.paper)
        .navigationTitle(Text(verbatim: "v\(route.number)"))
        .navigationBarTitleDisplayMode(.inline)
        .safeAreaInset(edge: .bottom) {
            if !route.isCurrent, !differences.isEmpty {
                Button("Restore…") { isRestoring = true }
                    .buttonStyle(.chjave)
                    .padding(.horizontal, 20)
                    .padding(.vertical, 12)
                    .background(Color.paper)
                    .overlay(alignment: .top) { Rule() }
            }
        }
        .sheet(isPresented: $isRestoring) {
            if let old {
                RestoreSheet(path: route.path, version: route.version, old: old, fields: differences) {
                    dismiss()
                }
            }
        }
        .task { await load() }
    }

    private func content(_ old: SecretData) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(verbatim: sentence(for: route.version.commit))
                        .font(.inter(20, weight: .semibold, relativeTo: .title3))
                        .foregroundStyle(.ink)
                    SystemLabel(verbatim: Date(timeIntervalSince1970: Double(route.version.commit.date)).formatted(date: .complete, time: .shortened))
                    if route.version.path != route.path {
                        SystemLabel("Then named \(route.version.path)")
                    }
                }
                .padding(20)
                Rule(strong: true)
                ForEach(Field.allCases.filter { !$0.value(in: old).isEmpty || differences.contains($0) }) { field in
                    line(field, old)
                }
            }
        }
    }

    private func line(_ field: Field, _ old: SecretData) -> some View {
        FieldRow(title: field.title) {
            Text(verbatim: field.display(in: old, revealed: isRevealed))
                .font(field == .password ? .mono(17, weight: .regular, relativeTo: .body) : .inter(17))
                .foregroundStyle(.ink)
                .privacySensitive(field == .password)
            if !route.isCurrent, differences.contains(field) {
                SystemLabel("Changed since", color: .warning)
            }
        } trailing: {
            if field == .password {
                IconButton(icon: isRevealed ? .Icons.eyeoff : .Icons.eye, label: isRevealed ? "Hide the password" : "Reveal the password", bordered: false) {
                    isRevealed.toggle()
                }
                IconButton(icon: .Icons.copy, label: "Copy the password", bordered: false) {
                    vault.copy(old.password, as: .password, of: route.path)
                }
            }
        }
    }

    /// The fields where this version differs from today.
    private var differences: [Field] {
        guard let old, let current else { return [] }
        return Field.differences(old, current)
    }

    private func load() async {
        do {
            old = try await vault.read(route.version)
            current = try await vault.read(route.path)
        } catch {
            failure = describe(error)
        }
    }
}

/// Which fields of the old version come back. The password is ticked when
/// it differs: that is what people come back for.
struct RestoreSheet: View {
    @Environment(VaultModel.self) private var vault
    @Environment(\.dismiss) private var dismiss
    let path: String
    let version: Version
    let old: SecretData
    let fields: [Field]
    let done: () -> Void

    @State private var chosen = FieldSet()
    @State private var isWorking = false
    @State private var failure: String?

    var body: some View {
        NavigationStack {
            VStack(alignment: .leading, spacing: 16) {
                Text("The fields ticked take their old value, as a new version. The current one stays in the history.")
                    .font(.inter(16))
                    .foregroundStyle(.secondaryInk)
                    .fixedSize(horizontal: false, vertical: true)
                VStack(spacing: 0) {
                    ForEach(fields) { field in
                        Toggle(isOn: $chosen[field]) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(verbatim: field.title)
                                    .font(.inter(17))
                                Text(verbatim: field.display(in: old, revealed: false))
                                    .font(.inter(14))
                                    .foregroundStyle(.secondaryInk)
                                    .lineLimit(1)
                            }
                        }
                        .tint(.ink)
                        .padding(.vertical, 10)
                        Rule()
                    }
                }
                if let failure {
                    Notice(text: failure, kind: .danger)
                }
                Spacer()
                Button {
                    Task { await restore() }
                } label: {
                    if isWorking { ProgressView() } else { Text("Restore") }
                }
                .buttonStyle(.chjave)
                .disabled(chosen.isEmpty || isWorking)
            }
            .padding(20)
            .background(Color.paper)
            .navigationTitle("Restore")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel", role: .cancel) { dismiss() }
                }
            }
        }
        .presentationDetents([.medium, .large])
        .onAppear {
            if let first = fields.contains(.password) ? .password : fields.first {
                chosen[first] = true
            }
        }
    }

    private func restore() async {
        isWorking = true
        defer { isWorking = false }
        do {
            let names = Field.allCases.filter { chosen[$0] }.map(\.rawValue)
            try await vault.restore(names, of: path, from: version)
            dismiss()
            done()
        } catch {
            failure = describe(error)
        }
    }
}
