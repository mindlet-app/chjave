import ChjaveCore
import ChjaveNotices
import Foundation
import Observation

extension Topic {
    /// Someone else changed a shared space, or asks to read it.
    static let changes = Topic("changes")
}

/// What the others do in the shared spaces, for whoever is not looking at
/// the window. It fetches their changes from time to time, and says them if
/// the person asked for it.
@MainActor
final class TeamModel {
    /// How often to look for what the others did. Only with a shared space:
    /// alone, the store syncs after each change and when asked.
    private static let interval: TimeInterval = 600

    private let vault: VaultModel
    private let notices: Notices
    private var clock: Timer?
    private var lastNews: SyncNews?

    init(vault: VaultModel, notices: Notices) {
        self.vault = vault
        self.notices = notices
    }

    func start() {
        let clock = Timer(timeInterval: Self.interval, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.fetch() }
        }
        clock.tolerance = 60
        RunLoop.main.add(clock, forMode: .common)
        self.clock = clock
        lastNews = vault.news
        observe()
    }

    private func fetch() {
        guard !vault.sharedSpaces.isEmpty else { return }
        Task { await vault.synchronize() }
    }

    private func observe() {
        withObservationTracking {
            _ = vault.news
            _ = vault.spaceKeys
            _ = notices.isOn(.changes)
        } onChange: { [weak self] in
            Task { @MainActor in self?.observe() }
        }
        let news = vault.news == lastNews ? nil : vault.news
        lastNews = vault.news
        Task {
            if let news { await tell(news) }
            await tellRequests()
        }
    }

    /// One notice for each sync: the change itself when it is alone, else
    /// who and how many.
    private func tell(_ news: SyncNews) async {
        guard notices.isOn(.changes) else { return }
        let me = await vault.author()
        let lines = news.commits
            .filter { !$0.space.isEmpty && $0.author != me }
            .map { (commit: $0, change: describeChange(commit: $0)) }
            // Whoever joins is told by their request, below.
            .filter { $0.change.kind != .joined }
        guard let first = lines.first else { return }
        let notice: Notice
        if lines.count == 1 {
            notice = Notice(
                id: "change/" + first.commit.id, title: ManagerModel.title(of: first.commit.space),
                body: ChangeSentence.text(of: first.commit, change: first.change, isMine: false), target: first.change.path)
        } else {
            let names = Set(lines.map { Formats.name(of: $0.commit.author) }).sorted()
            let spaces = Set(lines.map(\.commit.space)).sorted()
            notice = Notice(
                id: "change/" + first.commit.id, title: ListFormatter.localizedString(byJoining: spaces),
                body: String(localized: .noticeChanges(count: lines.count, names: ListFormatter.localizedString(byJoining: names))),
                target: spaces.count == 1 ? spaces[0] : nil)
        }
        await notices.send(notice, about: .changes)
    }

    /// Someone who asks to read a space waits for you: said once.
    private func tellRequests() async {
        for (space, keys) in vault.spaceKeys {
            for request in keys.requests {
                let id = "request/" + space + "/" + request.key.fingerprint
                guard notices.lastSent(id) == nil else { continue }
                await notices.send(
                    Notice(
                        id: id, title: space,
                        body: String(localized: .spaceRequest(name: Formats.name(of: request.key.userId))), target: space),
                    about: .changes)
            }
        }
    }
}
