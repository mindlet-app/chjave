import ChjaveAssistant
import Foundation
import Observation

/// "Tidy my store": what will leave the Mac, then the plan the assistant
/// proposes, each move accepted or skipped by the person, one at a time.
@MainActor
@Observable
final class TidyModel {
    enum Step: Equatable {
        /// What is sent, and to whom: nothing has left yet.
        case consent
        case asking
        case plan
        case failed
    }

    enum State: Equatable {
        case pending, moving, done, skipped
        case failed(String)
    }

    /// One move of the plan, and what became of it.
    struct Line: Identifiable, Equatable {
        let move: Move
        var state: State = .pending
        /// People who could not read the entry and will once it is moved.
        var newReaders: [String] = []
        /// People who will no longer read it.
        var lostReaders: [String] = []
        /// The entry is encrypted again: its folder has other keys.
        var reencrypts = false

        var id: String { move.from }
    }

    let entries: [String]
    let sharedFolders: [String]
    let provider: String
    let modelName: String
    /// A key is saved for the provider.
    let isReady: Bool

    private(set) var step: Step = .consent
    private(set) var summary = ""
    private(set) var lines: [Line] = []
    private(set) var focus = 0
    private(set) var failure: Failure?
    /// The question in flight: closing the sheet drops it.
    var asking: Task<Void, Never>?

    init(entries: [String], sharedFolders: [String], provider: String, modelName: String, isReady: Bool) {
        self.entries = entries
        self.sharedFolders = sharedFolders
        self.provider = provider
        self.modelName = modelName
        self.isReady = isReady
        if !isReady { failure = Failure(assistant: AssistantError.noKey, provider: provider) }
    }

    var canAsk: Bool { isReady && (step == .consent || step == .failed) }

    var doneCount: Int { lines.count { $0.state == .done } }
    var skippedCount: Int { lines.count { $0.state == .skipped } }
    var leftCount: Int { lines.count { $0.state == .pending || $0.state == .moving } }
    var isMoving: Bool { lines.contains { $0.state == .moving } }
    /// Every move was decided: the sheet only has to close.
    var isFinished: Bool { step == .plan && leftCount == 0 }

    var focusedLine: Line? { lines.indices.contains(focus) ? lines[focus] : nil }

    func startAsking() {
        step = .asking
        failure = nil
    }

    func show(_ plan: TidyPlan, readers: [String: (new: [String], lost: [String], reencrypts: Bool)]) {
        summary = plan.summary
        lines = plan.moves.map { move in
            let change = readers[move.from]
            return Line(
                move: move, newReaders: change?.new ?? [], lostReaders: change?.lost ?? [],
                reencrypts: change?.reencrypts ?? false)
        }
        focus = 0
        step = .plan
    }

    func fail(_ failure: Failure) {
        self.failure = failure
        step = .failed
    }

    func moveFocus(by offset: Int) {
        guard !lines.isEmpty else { return }
        focus = min(max(focus + offset, 0), lines.count - 1)
    }

    func setFocus(_ index: Int) {
        if lines.indices.contains(index) { focus = index }
    }

    func set(_ state: State, at index: Int) {
        guard lines.indices.contains(index) else { return }
        lines[index].state = state
        if state == .done || state == .skipped { focusNextPending(after: index) }
    }

    /// After a decision, the next move still to decide, below then above.
    private func focusNextPending(after index: Int) {
        let order = Array(lines.indices.dropFirst(index + 1)) + Array(lines.indices.prefix(index))
        if let next = order.first(where: { lines[$0].state == .pending }) { focus = next }
    }
}
