import ChjaveKit

/// A sheet that does one thing, which takes time and can fail: its button
/// waits while it is done, and the reason of a failure shows under it.
@MainActor
protocol SheetModel: AnyObject {
    var work: Work { get }
}

extension SheetModel {
    var isWorking: Bool { work.isRunning }
    var failure: Failure? { work.failure }
}

extension [String] {
    /// The one that takes the place of `name` when it goes: the next, else
    /// the one before.
    func neighbour(of name: String) -> String? {
        guard let index = firstIndex(of: name) else { return first }
        return indices.contains(index + 1) ? self[index + 1] : self[..<index].last
    }
}
