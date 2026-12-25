import ChjaveCore
import ChjaveKit
import Foundation
import Observation

/// The sheet of a conflict: what is chosen, in a `ConflictDraft`, and which
/// line the arrows act on.
@MainActor
@Observable
final class ConflictModel {
    private(set) var draft = ConflictDraft([])
    private(set) var isLoaded = false
    /// The line the arrows act on.
    private(set) var focus: ConflictDraft.Line?
    /// Shows the two passwords in clear.
    let reveal = Reveal()
    let loading = Work()
    let saving = Work()

    /// The name Git gives your own changes.
    private var author: String?
    private let services: Services
    private var task: Task<Void, Never>?

    init(services: Services) {
        self.services = services
    }

    var items: [ConflictDraft.Item] { draft.items }

    /// Reads the conflicting entries and decrypts both sides of each. Calls
    /// `locked` when Chjave stayed locked: there is nothing to choose on.
    func open(locked: @escaping @MainActor () -> Void) {
        task = Task {
            let draft = await loading.run {
                author = await services.vault.author()
                return try await services.vault.conflictDraft { try await self.services.read($0) }
            }
            guard !Task.isCancelled else { return }
            if let draft {
                self.draft = draft
                focus = draft.lines.first
                isLoaded = true
            } else if loading.error == nil {
                locked()
            }
        }
    }

    /// The sheet closed: nothing more is decrypted for it.
    func close() {
        task?.cancel()
        reveal.hide()
    }

    // MARK: Who

    var theirsAuthor: String? { draft.theirsAuthor }

    /// The other side is you, on another device.
    var theirsIsMine: Bool { theirsAuthor == nil || theirsAuthor == author }

    // MARK: Choosing

    func choice(for line: ConflictDraft.Line) -> ConflictDraft.Side? { draft.choice(for: line) }

    func choose(_ side: ConflictDraft.Side, for line: ConflictDraft.Line) {
        draft.choose(side, for: line)
        focus = line
    }

    /// `←` and `→`: the version of the line in focus.
    func chooseOnFocus(_ side: ConflictDraft.Side) {
        if let focus { draft.choose(side, for: focus) }
    }

    /// `↑` and `↓`: the line in focus.
    func moveFocus(by offset: Int) {
        let lines = draft.lines
        guard !lines.isEmpty else { return }
        let index = focus.flatMap(lines.firstIndex(of:)) ?? (offset > 0 ? -1 : lines.count)
        focus = lines[min(max(index + offset, 0), lines.count - 1)]
    }

    /// Shows or hides the passwords.
    func toggleReveal() { reveal.toggle(for: services.settings.revealLifetime) }

    /// Writes the choice in one change, then sends it.
    func save() async -> Bool {
        guard !items.isEmpty else { return false }
        return await saving.completes { try await services.vault.settle(draft.settlements) }
    }
}
