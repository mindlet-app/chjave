import ChjaveCore
import Foundation
import Testing

@testable import ChjaveKit

/// The model over a real store of empty files: what it reads, and what it
/// keeps when the store closes under it.
@MainActor
struct VaultModelTests {
    private final class SandboxModel: VaultModel {
        let folder: StoreFolder
        var isLocked = false

        init(_ folder: StoreFolder) {
            self.folder = folder
            super.init()
        }

        override func openVault() throws -> Vault {
            guard !isLocked else { throw VaultError.KeyLocked(detail: "locked") }
            return try folder.open()
        }
    }

    private func model(_ entries: String...) throws -> SandboxModel {
        SandboxModel(try StoreFolder(entries: entries))
    }

    @Test func refreshReadsTheNamesAndOnlySpeaksOfChanges() async throws {
        let model = try model("mail", "vela/clients/aurore/ssh")
        #expect(!model.isLoaded)
        await model.refresh()
        #expect(model.isLoaded)
        #expect(model.entries.map(\.path) == ["mail", "vela/clients/aurore/ssh"])
        #expect(model.folders == ["vela", "vela/clients", "vela/clients/aurore"])
        #expect(model.entryCount(in: "vela") == 1)
        #expect(model.holds("vela/clients"))
        #expect(!model.holds("clients"))

        let revision = model.revision
        await model.refresh()
        #expect(model.revision == revision)
        try model.folder.add("new")
        await model.refresh()
        #expect(model.revision == revision + 1)
    }

    @Test func aUsedEntryComesFirstAndAFavoriteIsKept() async throws {
        let model = try model("a", "b")
        await model.markUsed("b")
        await model.setFavorite("a", true)
        #expect(model.entries.lastUsed.map(\.path) == ["b"])
        #expect(model.entries.favorites.map(\.path) == ["a"])
    }

    @Test func aClosedStoreForgetsAndSaysWhy() async throws {
        let model = try model("mail")
        await model.reload()
        model.close()
        #expect(model.entries.isEmpty)
        #expect(!model.isLoaded)
        model.isLocked = true
        await model.refresh()
        #expect(model.entries.isEmpty)
        #expect(model.failure == .KeyLocked(detail: "locked"))
        await #expect(throws: VaultError.self) { try await model.read("mail") }
    }

    @Test func aReadingThatEndsAfterTheStoreClosedIsDropped() async throws {
        let model = try model("mail")
        async let reading: Void = model.refresh()
        await Task.yield()
        model.close()
        model.isLocked = true
        await reading
        #expect(model.entries.isEmpty)
    }

    @Test func theNearestListDecidesWhoReads() async throws {
        let folder = try StoreFolder(entries: ["mail", "vela/site", "vela/clients/ssh"])
        try Data("AAAA\nBBBB\n".utf8).write(to: folder.root.appending(path: "store/vela/clients/.gpg-id"))
        let model = SandboxModel(folder)
        await model.refresh()
        #expect(model.keyCount(of: "vela/clients") == 2)
        #expect(model.keyCount(of: "vela") == 1)
        #expect(model.listFolder(of: "vela/clients/deep") == "vela/clients")
        #expect(model.sharedFolders == ["vela/clients"])
        #expect(model.entries(decidedBy: "vela").map(\.path) == ["vela/site"])
    }

    @Test func aFolderHoldsItsSubfolders() async throws {
        let model = try model("mail", "vela/site", "vela/clients/ssh", "velax/other")
        await model.refresh()
        #expect(model.entries(in: "vela").map(\.path) == ["vela/clients/ssh", "vela/site"])
        #expect(model.entries(in: "").count == 4)
        #expect(model.entries(in: "nowhere").isEmpty)
    }

    @Test func anEntryNeverTakesTheNameOfAnother() async throws {
        let model = try model("mail", "site")
        await model.refresh()
        await #expect(throws: VaultError.EntryExists(path: "site")) {
            try await model.update("mail", .with(password: "new"), movingTo: "site")
        }
        #expect(model.entries.map(\.path) == ["mail", "site"])
    }

    @Test func aStoreWithoutARemoteStaysHere() async throws {
        let model = try model("mail")
        await model.reload()
        await model.synchronize()
        #expect(model.syncBadge == .localOnly)
        #expect(!model.isSyncing)
    }
}

@MainActor
struct WorkTests {
    private struct Broken: Error {}

    @Test func aFailureStaysUntilTheNextTry() async {
        let work = Work()
        #expect(await work.run { throw Broken() } as Void? == nil)
        #expect(work.error is Broken)
        #expect(await work.run { 3 } == 3)
        #expect(work.error == nil)
        #expect(!work.isRunning)
    }

    @Test func aLockOrACancelIsNotAFailure() async {
        let work = Work()
        await work.run { throw Locked() }
        #expect(work.error == nil)
        await work.run { throw CancellationError() }
        #expect(work.error == nil)
    }

    @Test func aSecretHidesByItself() async throws {
        let reveal = Reveal()
        reveal.toggle(for: 0.05)
        #expect(reveal.isOn)
        try await Task.sleep(for: .milliseconds(400))
        #expect(!reveal.isOn)
        reveal.toggle(for: 60)
        reveal.toggle(for: 60)
        #expect(!reveal.isOn)
    }
}
