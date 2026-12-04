import ChjaveCore
import Foundation
import Observation

/// What the screens show. It asks the Rust core, then keeps the answer.
///
/// `@Observable` lets SwiftUI redraw a view when a property it reads changes.
/// `@MainActor` means every property is only touched from the main thread,
/// the one that draws.
@MainActor
@Observable
final class StoreModel {
    /// The entries of the store, sorted by path. Empty until `reload()` ran.
    private(set) var entries: [Entry] = []
    /// Why the store could not be read, in the core's own words.
    private(set) var failure: String?

    /// The standard location of a `pass` store.
    let storeURL = FileManager.default.homeDirectoryForCurrentUser.appending(path: ".password-store")

    func reload() async {
        do {
            entries = try await Self.readEntries(at: storeURL)
            failure = nil
        } catch {
            entries = []
            failure = error.localizedDescription
        }
    }

    /// Calls into Rust. `@concurrent` runs it off the main thread, so reading
    /// a large store never freezes the window.
    @concurrent
    private nonisolated static func readEntries(at url: URL) async throws -> [Entry] {
        try listEntries(storePath: url.path(percentEncoded: false))
    }
}
