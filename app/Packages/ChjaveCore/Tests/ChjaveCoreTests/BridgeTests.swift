import ChjaveCore
import Foundation
import Testing

/// These tests cross the bridge for real: Swift calls the compiled Rust core.
/// They guard the plumbing, not the logic, which is tested in Rust.
struct BridgeTests {
    @Test func listsEntriesThroughTheBridge() throws {
        let files = FileManager.default
        let root = files.temporaryDirectory.appending(path: "chjave-\(UUID().uuidString)")
        try files.createDirectory(at: root.appending(path: "mindlet"), withIntermediateDirectories: true)
        defer { try? files.removeItem(at: root) }
        try Data().write(to: root.appending(path: "mindlet/github.gpg"))
        try Data().write(to: root.appending(path: "qonto.gpg"))
        try Data().write(to: root.appending(path: ".gpg-id"))

        let entries = try listEntries(storePath: root.path(percentEncoded: false))

        #expect(entries.map(\.path) == ["mindlet/github", "qonto"])
        #expect(entries.first?.folder == "mindlet")
        #expect(entries.first?.name == "github")
    }

    @Test func reportsAStoreThatDoesNotExist() {
        #expect(throws: StoreError.self) {
            try listEntries(storePath: "/nowhere/chjave-missing-store")
        }
    }

    @Test func searchesThroughTheBridge() {
        let entries = [
            Entry(path: "banque/qonto", folder: "banque", name: "qonto"),
            Entry(path: "mindlet/github", folder: "mindlet", name: "github"),
        ]

        let hits = searchEntries(entries: entries, query: "git")

        #expect(hits.map(\.entry.path) == ["mindlet/github"])
        #expect(hits.first?.namePositions == [0, 1, 2])
        #expect(searchEntries(entries: entries, query: "").count == 2)
    }
}
