import ChjaveAssistant
import ChjaveCore
import ChjaveKit
import Foundation

/// "Tidy my store": asking the assistant for a plan, then each move.
extension ManagerModel {
    var canTidy: Bool {
        screen == .main && sheet == nil && form == nil && importing == nil && !vault.entries.isEmpty
    }

    /// Opens the sheet on what will be sent. Nothing leaves before `askTidyPlan`.
    func openTidy() {
        guard canTidy else { return }
        let assistant = services.assistant
        assistant.refresh()
        sheet = .tidy(
            TidyModel(
                entries: vault.entries.map(\.path), sharedFolders: vault.sharedFolders,
                provider: assistant.provider.name, modelName: assistant.model.name, isReady: assistant.isReady))
    }

    func askTidyPlan() {
        guard case .tidy(let tidy) = sheet, tidy.canAsk else { return }
        let assistant = services.assistant
        tidy.startAsking()
        tidy.asking = Task {
            do {
                let plan = try await assistant.tidy(entries: tidy.entries, sharedFolders: tidy.sharedFolders)
                guard !Task.isCancelled else { return }
                tidy.show(plan, readers: await readerChanges(plan.moves))
            } catch {
                guard !Task.isCancelled else { return }
                tidy.fail(Failure(assistant: error, provider: assistant.provider.name))
            }
        }
    }

    /// Who gains or loses an entry by each move. GnuPG is asked only when
    /// the two places are not encrypted for the same keys.
    private func readerChanges(_ moves: [Move]) async -> [String: (new: [String], lost: [String], reencrypts: Bool)] {
        var changes: [String: (new: [String], lost: [String], reencrypts: Bool)] = [:]
        for move in moves {
            guard Set(await vault.recipients(of: move.from)) != Set(await vault.recipients(of: move.to)) else { continue }
            let before = await vault.readers(of: move.from)
            let after = await vault.readers(of: move.to)
            let kept = Set(before.map(\.fingerprint))
            let then = Set(after.map(\.fingerprint))
            changes[move.from] = (
                after.filter { !kept.contains($0.fingerprint) }.map(Self.name(of:)),
                before.filter { !then.contains($0.fingerprint) }.map(Self.name(of:)),
                true
            )
        }
        return changes
    }

    private static func name(of key: KeyInfo) -> String {
        key.userId.isEmpty ? Fingerprint.short(key.fingerprint) : Identity.name(of: key.userId)
    }

    /// `↵`: makes the move in focus. One commit, sent at once.
    func acceptMove() {
        guard case .tidy(let tidy) = sheet, tidy.step == .plan, !tidy.isMoving, let line = tidy.focusedLine,
            line.state == .pending
        else { return }
        let index = tidy.focus
        let wasSelected = selection == line.move.from
        tidy.set(.moving, at: index)
        Task {
            // Moving to a folder with other keys decrypts the entry first.
            if line.reencrypts, await !services.lock.ensureUnlocked() {
                tidy.set(.pending, at: index)
                return
            }
            do {
                try await vault.move(line.move.from, to: line.move.to)
                tidy.set(.done, at: index)
                // The entry on screen follows its move.
                if wasSelected { select(line.move.to) }
            } catch {
                tidy.set(.failed(String(localized: Failure(error).title)), at: index)
            }
        }
    }

    /// `⌫`: leaves the entry where it is.
    func skipMove() {
        guard case .tidy(let tidy) = sheet, tidy.step == .plan, let line = tidy.focusedLine, line.state == .pending
        else { return }
        tidy.set(.skipped, at: tidy.focus)
    }

    func closeTidy() {
        guard case .tidy(let tidy) = sheet, !tidy.isMoving else { return }
        tidy.asking?.cancel()
        sheet = nil
        if tidy.doneCount > 0 {
            Task { await journal.refresh() }
            health.markStale()
        }
    }
}
