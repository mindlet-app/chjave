import Observation

/// Calls `change` after each change of what `read` reads, until `owner` is
/// gone. For what is not a view: a window, an icon, a reminder.
@MainActor
public func follow<Owner: AnyObject & Sendable>(
    _ owner: Owner, _ read: @escaping @MainActor (Owner) -> Void, change: @escaping @MainActor (Owner) -> Void
) {
    withObservationTracking {
        read(owner)
    } onChange: { [weak owner] in
        // Called before the value changes: wait for the next turn to read it.
        Task { @MainActor in
            guard let owner else { return }
            change(owner)
            follow(owner, read, change: change)
        }
    }
}
