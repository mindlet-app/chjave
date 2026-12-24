import AppKit
import Observation

/// What the app carries for the rest of the Mac: the command `chjave` for
/// the terminal, and the extension for the browsers.
///
/// Nothing is decided here. The app asks the program it carries, `chjave
/// __app …`, which looks, does what a button asks, and answers with how
/// things stand (see `crates/chjave-cli/src/app`). Nothing is set up without
/// a click.
@MainActor
@Observable
final class ToolsModel {
    /// The answer of the program.
    struct State: Decodable, Equatable {
        struct Command: Decodable, Equatable {
            /// Another `chjave`, which belongs to the person.
            struct Other: Decodable, Equatable {
                let path: String
                let version: String?
            }

            /// Our link, when there is one.
            let link: String?
            /// Its folder, or the one it would go in.
            let folder: String
            /// True when the terminal is known to look in that folder.
            let inPath: Bool
            let other: Other?
            /// What makes the terminal look there, and the file it goes in.
            let pathLine: String
            let pathFile: String
        }

        struct Browser: Decodable, Equatable, Identifiable {
            enum State: String, Decodable { case off, on, broken }

            let browser: String
            let name: String
            /// "chrome://extensions".
            let page: String
            let state: State
            /// The program it starts, when it is not the one of this app.
            let other: String?

            var id: String { browser }
        }

        struct Extension: Decodable, Equatable {
            let folder: String
            let isCopied: Bool
        }

        struct Problem: Decodable, Equatable {
            enum Kind: String, Decodable { case passing, occupied, failed }

            let kind: Kind
            let detail: String
        }

        let version: String
        /// The app runs from a disk image: nothing can lead to it for long.
        let isPassing: Bool
        let command: Command
        let browsers: [Browser]
        let `extension`: Extension
        let problem: Problem?
    }

    /// What a button asks.
    enum Request {
        case look, link, unlink, install(browser: String), uninstall(browser: String)

        var words: [String] {
            switch self {
            case .look: ["status"]
            case .link: ["link"]
            case .unlink: ["unlink"]
            case .install(let browser): ["install", browser]
            case .uninstall(let browser): ["uninstall", browser]
            }
        }
    }

    /// Nil until it was looked at once.
    private(set) var state: State?
    private(set) var failure: Failure?
    private(set) var isWorking = false

    /// Reads how things stand again: all of it can change outside Chjave.
    func refresh() async {
        await ask(.look)
    }

    func ask(_ request: Request) async {
        guard !isWorking else { return }
        isWorking = true
        defer { isWorking = false }
        do {
            let answer = try await Self.run(request.words)
            let decoder = JSONDecoder()
            decoder.keyDecodingStrategy = .convertFromSnakeCase
            let state = try decoder.decode(State.self, from: answer)
            self.state = state
            failure = state.problem.map(Failure.init)
        } catch {
            failure = Failure(error)
        }
    }

    /// At each start: puts right what Chjave had set up, when the app was
    /// moved or brought up to date. Adds nothing.
    func repair() {
        Task { _ = try? await Self.run(["repair"]) }
    }

    /// Selects the folder of the extension in Finder: there, it is dragged
    /// to the browser or found by its window.
    func showExtension() {
        guard let folder = state?.extension.folder else { return }
        NSWorkspace.shared.activateFileViewerSelecting([URL(filePath: folder)])
    }

    /// The program in the app. By its place, not `url(forAuxiliaryExecutable:)`:
    /// that one looks in `MacOS` first, where `chjave` is the app itself on a
    /// disk that does not tell capitals apart.
    private nonisolated static var program: URL {
        Bundle.main.bundleURL.appending(path: "Contents/Helpers/chjave")
    }

    /// Runs the program off the main thread, and gives back what it printed.
    @concurrent
    private nonisolated static func run(_ words: [String]) async throws -> Data {
        let process = Process()
        process.executableURL = program
        process.arguments = ["__app"] + words
        let output = Pipe()
        process.standardInput = FileHandle.nullDevice
        process.standardOutput = output
        process.standardError = FileHandle.nullDevice
        try process.run()
        let answer = try output.fileHandleForReading.readToEnd() ?? Data()
        process.waitUntilExit()
        return answer
    }
}

extension Failure {
    /// Why the program the app carries did not do what was asked.
    fileprivate init(_ problem: ToolsModel.State.Problem) {
        switch problem.kind {
        case .passing:
            self.init(label: .errorLabelGeneric, title: .settingsToolsPassingTitle, detail: .settingsToolsPassingDetail)
        case .occupied:
            self.init(
                label: .errorLabelGeneric, title: .settingsToolsOccupiedTitle,
                detail: .settingsToolsOccupiedDetail(path: Formats.tilde(problem.detail)))
        case .failed:
            self.init(label: .errorLabelGeneric, title: .errorUnknownTitle, detail: .errorUnknownDetail)
            technical = problem.detail
        }
    }
}
