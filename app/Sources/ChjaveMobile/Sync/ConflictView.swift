import ChjaveCore
import ChjaveKit
import SwiftUI

/// Settling a conflict: for each field both sides changed, two choices,
/// each saying who changed it and when. A choice is already made where it
/// can be guessed; the secrets stay masked until asked.
struct ConflictView: View {
    @Environment(PhoneVault.self) private var vault
    @Environment(\.dismiss) private var dismiss
    @State private var model: ConflictModel?
    @State private var isRevealed = false

    var body: some View {
        NavigationStack {
            Group {
                if let model, model.isLoaded {
                    content(model)
                } else {
                    ProgressView()
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
            .background(Color.paper)
            .navigationTitle("Conflict")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Later", role: .cancel) { dismiss() }
                }
                ToolbarItem(placement: .topBarTrailing) {
                    IconButton(icon: isRevealed ? .Icons.eyeoff : .Icons.eye, label: isRevealed ? "Hide the passwords" : "Reveal the passwords") {
                        isRevealed.toggle()
                    }
                }
            }
        }
        .task {
            let model = ConflictModel(vault: vault)
            self.model = model
            await model.load()
        }
    }

    private func content(_ model: ConflictModel) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                VStack(alignment: .leading, spacing: 8) {
                    SystemLabel("Conflict", color: .danger)
                    Text(title(model))
                        .font(.inter(24, weight: .semibold, relativeTo: .title2))
                        .foregroundStyle(.ink)
                    Text("Both sides changed it before syncing. Nothing is lost: choose what stays, field by field. Both versions stay in the history.")
                        .font(.inter(16))
                        .foregroundStyle(.secondaryInk)
                        .fixedSize(horizontal: false, vertical: true)
                }
                if let failure = model.failure {
                    Notice(text: failure, kind: .danger)
                }
                ForEach(model.draft.items) { item in
                    VStack(alignment: .leading, spacing: 12) {
                        if model.draft.items.count > 1 {
                            SystemLabel(verbatim: item.path, color: .ink)
                        }
                        ForEach(item.lines, id: \.self) { line in
                            choice(line, item: item, model: model)
                        }
                    }
                }
            }
            .padding(20)
        }
        .safeAreaInset(edge: .bottom) {
            Button {
                Task {
                    if await model.save() { dismiss() }
                }
            } label: {
                if model.isSaving { ProgressView() } else { Text("Keep this choice") }
            }
            .buttonStyle(.chjave)
            .disabled(model.draft.items.isEmpty || model.isSaving)
            .padding(.horizontal, 20)
            .padding(.vertical, 12)
            .background(Color.paper)
            .overlay(alignment: .top) { Rule() }
        }
    }

    private func title(_ model: ConflictModel) -> String {
        if model.draft.items.count == 1, let item = model.draft.items.first {
            return String(localized: "Two versions of \(item.path).")
        }
        return String(localized: "\(model.draft.items.count) entries changed on both sides.")
    }

    private func choice(_ line: ConflictDraft.Line, item: ConflictDraft.Item, model: ConflictModel) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            SystemLabel(verbatim: line.field?.title ?? String(localized: "The entry"))
            option(.mine, line: line, item: item, model: model)
            option(.theirs, line: line, item: item, model: model)
        }
    }

    private func option(
        _ side: ConflictDraft.Side, line: ConflictDraft.Line, item: ConflictDraft.Item, model: ConflictModel
    ) -> some View {
        let isChosen = model.draft.choice(for: line) == side
        return Button {
            model.choose(side, for: line)
        } label: {
            HStack(alignment: .top, spacing: 12) {
                Rectangle()
                    .fill(isChosen ? Color.ink : .clear)
                    .frame(width: 10, height: 10)
                    .padding(3)
                    .border(Color.ink, width: 1)
                    .padding(.top, 3)
                VStack(alignment: .leading, spacing: 4) {
                    HStack {
                        Text(side == .mine ? String(localized: "This iPhone") : who(item.version(.theirs), model: model))
                            .font(.inter(16, weight: .semibold))
                        Spacer()
                        if let version = item.version(side) {
                            SystemLabel(verbatim: Date(unixSeconds: version.commit.date).formatted(date: .abbreviated, time: .shortened))
                        }
                    }
                    Text(verbatim: value(line, item.secret(side)))
                        .font(line.field == .password ? .mono(15, weight: .regular, relativeTo: .body) : .inter(15))
                        .foregroundStyle(.secondaryInk)
                        .lineLimit(3)
                        .privacySensitive(line.field == .password)
                }
            }
            .foregroundStyle(.ink)
            .padding(14)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(isChosen ? Color.surface : .clear)
            .overlay {
                Rectangle().strokeBorder(isChosen ? Color.ink : .hairline, lineWidth: isChosen ? 2 : 1)
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }

    /// The other side: a name from Git, or "Your Mac" when it is you.
    private func who(_ version: Version?, model: ConflictModel) -> String {
        guard let author = version?.commit.author, author != model.author else {
            return String(localized: "Your other device")
        }
        return author
    }

    private func value(_ line: ConflictDraft.Line, _ secret: SecretData?) -> String {
        guard let secret else { return String(localized: "Deleted") }
        guard let field = line.field else { return String(localized: "Kept") }
        return field.display(in: secret, revealed: isRevealed)
    }
}
