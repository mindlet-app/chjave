import Observation

/// The vault stayed locked, or was locked on the way: there is nothing to
/// say, the locked screen already says it.
public struct Locked: Error {
    public init() {}
}

/// Something that takes time and can fail: a button that waits, then a
/// message under it. One at a time; trying again forgets the last failure.
@MainActor
@Observable
public final class Work {
    public private(set) var isRunning = false
    /// Why the last one failed. Each app has its own words for it.
    public private(set) var error: (any Error)?

    public init() {}

    /// Runs `job`. Nil when it failed, or when another one was running.
    /// Cancelled or locked on the way, it stops without a word.
    @discardableResult
    public func run<Result>(_ job: () async throws -> Result) async -> Result? {
        guard !isRunning else { return nil }
        isRunning = true
        error = nil
        defer { isRunning = false }
        do {
            return try await job()
        } catch is Locked {
        } catch is CancellationError {
        } catch {
            self.error = error
        }
        return nil
    }

    /// The same for a job that gives nothing: true when it went to its end.
    @discardableResult
    public func completes(_ job: () async throws -> Void) async -> Bool {
        await run(job) != nil
    }

    public func fail(_ error: any Error) { self.error = error }

    public func forgetError() { error = nil }
}
