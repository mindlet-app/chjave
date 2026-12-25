import ChjaveCore
import ChjaveKit
import Observation

/// A sync stopped on entries both sides changed: what is chosen for each. The
/// rules are those of `ConflictDraft`, the same on the Mac.
@MainActor
@Observable
final class ConflictModel {
    private(set) var draft = ConflictDraft([])
    private(set) var isLoaded = false
    private(set) var author: String?
    private let loading = Work()
    private let saving = Work()
    private let vault: PhoneVault

    init(vault: PhoneVault) {
        self.vault = vault
    }

    var isSaving: Bool { saving.isRunning }
    var failure: String? { saving.failure ?? loading.failure }

    func load() async {
        author = await vault.author()
        if let fresh = await loading.run({ try await vault.conflictDraft { try await vault.read($0) } }) { draft = fresh }
        isLoaded = true
    }

    func choose(_ side: ConflictDraft.Side, for line: ConflictDraft.Line) { draft.choose(side, for: line) }

    /// Writes the choice in one change, then sends it.
    func save() async -> Bool {
        guard !draft.items.isEmpty else { return false }
        return await saving.completes { try await vault.settle(draft.settlements) }
    }
}
