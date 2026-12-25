import ChjaveCore
import Testing

@testable import ChjaveKit

struct FolderTreeTests {
    private let entries: [Entry] = [
        .named("mail"), .named("vela/site"), .named("vela/clients/aurore/ssh"), .named("vela/clients/indigo/ssh"),
        .named("nordlys/api"),
    ]

    @Test func aClosedFolderHidesWhatIsInside() {
        let lines = FolderTree.lines(of: entries, open: [])

        #expect(lines.map(\.path) == ["nordlys", "vela"])
        #expect(lines.map(\.count) == [1, 3])
        #expect(lines.map(\.hasChildren) == [false, true])
    }

    @Test func anOpenFolderShowsItsOwnUnderIt() {
        let lines = FolderTree.lines(of: entries, open: ["vela", "vela/clients"])

        #expect(lines.map(\.path) == ["nordlys", "vela", "vela/clients", "vela/clients/aurore", "vela/clients/indigo"])
        #expect(lines.map(\.depth) == [0, 0, 1, 2, 2])
        #expect(lines.last?.name == "indigo")
    }

    @Test func aFolderDoesNotHoldTheOneThatStartsLikeIt() {
        #expect(FolderTree.contains("vela", "vela/clients"))
        #expect(FolderTree.contains("vela", "vela"))
        #expect(!FolderTree.contains("vela", "velax/clients"))
    }

    @Test(arguments: [("a/b/c", "a/b", "c"), ("a", "", "a"), ("", "", "")])
    func aPathSplitsAndJoins(path: String, parent: String, name: String) {
        #expect(FolderTree.parent(of: path) == parent)
        #expect(FolderTree.name(of: path) == name)
        #expect(FolderTree.join(parent, name) == path)
    }

    @Test func foldersSortAsPeopleRead() {
        #expect(FolderTree.sorted(["projet 10", "projet 2", "Été", "eau"]) == ["eau", "Été", "projet 2", "projet 10"])
    }

    @Test(arguments: [(" /a// b/", "a/b"), ("mail", "mail"), ("a / b", "a/b"), (" / ", "")])
    func whatWasTypedLosesItsStraySlashes(typed: String, path: String) {
        #expect(FolderTree.trimmed(typed) == path)
    }

    @Test(arguments: ["", "a//b", "/a", "a/", ".git", "a/.hidden", " a", "a/b "])
    func aNameThatCannotBeWrittenIsRefused(path: String) {
        #expect(!FolderTree.isValid(path))
    }

    @Test(arguments: ["mail", "a/b/c", "été 2026/clé wifi", "site.example"])
    func anOrdinaryNameIsAccepted(path: String) {
        #expect(FolderTree.isValid(path))
    }
}
