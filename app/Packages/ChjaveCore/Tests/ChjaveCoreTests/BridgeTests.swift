import ChjaveCore
import Foundation
import Testing

/// These tests cross the bridge for real: Swift calls the compiled Rust core.
/// They guard the plumbing, not the logic, which is tested in Rust. Nothing
/// here decrypts: that needs GnuPG and a key, and is covered by the core's
/// end-to-end test.
struct BridgeTests {
    /// A store made of empty files, in a temporary folder, with its own
    /// usage file. Removed when the test ends.
    final class Sandbox {
        let root: URL
        let store: URL
        let data: URL

        init(entries: [String]) throws {
            let files = FileManager.default
            root = files.temporaryDirectory.appending(path: "chjave-\(UUID().uuidString)")
            store = root.appending(path: "store")
            data = root.appending(path: "data")
            for entry in entries {
                let file = store.appending(path: entry + ".gpg")
                try files.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
                try Data().write(to: file)
            }
            try Data("0123456789ABCDEF\n".utf8).write(to: store.appending(path: ".gpg-id"))
        }

        deinit { try? FileManager.default.removeItem(at: root) }

        func open() throws -> Vault {
            try Vault.open(storePath: store.path(percentEncoded: false), dataDir: data.path(percentEncoded: false))
        }
    }

    @Test func listsEntriesThroughTheBridge() throws {
        let sandbox = try Sandbox(entries: ["mindlet/github", "qonto"])
        let entries = try sandbox.open().entries()

        #expect(entries.map(\.path) == ["mindlet/github", "qonto"])
        #expect(entries.first?.folder == "mindlet")
        #expect(entries.first?.name == "github")
        #expect(entries.first?.hasOtp == nil)
    }

    @Test func usedEntriesComeFirst() throws {
        let sandbox = try Sandbox(entries: ["a", "b", "c"])
        let vault = try sandbox.open()

        vault.markUsed(path: "c")

        let entries = try vault.entries()
        #expect(entries.map(\.path) == ["c", "a", "b"])
        #expect(entries.first?.lastUsed != nil)
        #expect(try vault.recent(limit: 3).map(\.path) == ["c"])
    }

    @Test func aFavoriteComesFirstAndIsKeptOnThisMac() throws {
        let sandbox = try Sandbox(entries: ["a", "b", "perso/forum"])
        let vault = try sandbox.open()
        vault.markUsed(path: "b")

        vault.setFavorite(path: "perso/forum", favorite: true)
        #expect(try vault.entries().map(\.path) == ["perso/forum", "b", "a"])
        // Another launch of the app still knows it.
        #expect(try sandbox.open().entries().first?.isFavorite == true)

        vault.setFavorite(path: "perso/forum", favorite: false)
        #expect(try vault.entries().allSatisfy { !$0.isFavorite })
    }

    @Test func describesAFolderWithoutOpeningAnything() throws {
        let sandbox = try Sandbox(entries: [
            "clients/indigo/dev/stripe", "clients/indigo/prod/ovh", "clients/indigo/shop.example.com", "perso/forum",
        ])
        let overview = try sandbox.open().folderOverview(folder: "clients/indigo")

        #expect(overview.keys.map(\.name) == ["stripe"])
        #expect(overview.places.map(\.name) == ["", "dev", "prod"])
        #expect(overview.places.map(\.folder) == ["clients/indigo", "clients/indigo/dev", "clients/indigo/prod"])
        #expect(overview.places.first?.accounts.first?.site == "https://shop.example.com")
        #expect(overview.places.last?.accounts.first?.site == nil)
        // This store has no Git history.
        #expect(overview.lastChange == nil)
    }

    @Test func reportsAStoreThatDoesNotExist() {
        #expect {
            _ = try Vault.open(storePath: "/nowhere/chjave-missing-store", dataDir: nil)
        } throws: { error in
            guard case VaultError.StoreMissing = error else { return false }
            return true
        }
    }

    @Test func namesTheErrorOfAMissingEntry() throws {
        let sandbox = try Sandbox(entries: ["a"])
        let vault = try sandbox.open()
        #expect {
            _ = try vault.read(path: "missing")
        } throws: { error in
            guard case VaultError.EntryNotFound(let path) = error else { return false }
            return path == "missing"
        }
    }

    @Test func searchesThroughTheBridge() throws {
        let sandbox = try Sandbox(entries: ["banque/qonto", "mindlet/github"])
        let entries = try sandbox.open().entries()

        let hits = searchEntries(entries: entries, query: "git")

        #expect(hits.map(\.entry.path) == ["mindlet/github"])
        #expect(hits.first?.namePositions == [0, 1, 2])
        #expect(searchEntries(entries: entries, query: "").count == 2)
    }

    @Test func computesATwoFactorCode() throws {
        // The first test vector of RFC 6238, at 59 seconds.
        let uri = "otpauth://totp/Example:ada?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&digits=8&issuer=Example"
        let code = try otpCode(uri: uri, unixSeconds: 59)

        #expect(code.code == "94287082")
        #expect(code.remaining == 1)
        #expect(code.issuer == "Example")
        #expect(throws: VaultError.self) { _ = try otpCode(uri: "not an address", unixSeconds: 0) }
    }

    @Test func generatesPasswords() {
        let random = generatePassword(recipe: .random(length: 20, digits: true, symbols: true, avoidLookalikes: false))
        #expect(random.password.count == 20)
        #expect(random.strength == .veryStrong)

        let pin = generatePassword(recipe: .pin(length: 6))
        let onlyDigits = pin.password.allSatisfy { $0.isNumber }
        #expect(onlyDigits)
        #expect(pin.strength == .weak)
    }

    @Test func inspectsWithoutFailing() {
        let health = inspectHealth(storePath: "/nowhere/chjave-missing-store")
        #expect(!health.storeExists)
        #expect(health.entryCount == 0)
    }
}
