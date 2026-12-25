/// Runs `work` off the main thread: where Rust, the disk and the programs it
/// starts belong. `@concurrent` is what moves it there.
@concurrent
public nonisolated func offMain<Result: Sendable>(_ work: @Sendable () throws -> Result) async rethrows -> Result {
    try work()
}
