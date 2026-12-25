import ChjaveCore
import Foundation

/// What the sync is doing, or how the last one ended.
public enum SyncActivity: Equatable, Sendable {
    case idle
    case syncing
    /// The last attempt could not reach the remote.
    case offline
    case conflict
    case failed(VaultError)

    public init(_ error: any Error) {
        switch error {
        case VaultError.Offline: self = .offline
        case VaultError.Conflict: self = .conflict
        default: self = .failed(error as? VaultError ?? .Io(message: error.localizedDescription))
        }
    }

    /// How much it asks for the person: what stands for several spaces is the
    /// worst of them.
    fileprivate var weight: Int {
        switch self {
        case .idle: 0
        case .offline: 1
        case .failed: 2
        case .conflict: 3
        case .syncing: 4
        }
    }
}

extension Sequence<SyncActivity> {
    public var worst: SyncActivity { self.max { $0.weight < $1.weight } ?? .idle }
}

/// The sync state, reduced to what a person needs to know.
public enum SyncBadge: Equatable, Sendable {
    case upToDate
    case toSend(Int)
    case syncing
    case offline(waiting: Int)
    case conflict
    case failed
    /// The store has no remote: it lives on this device only.
    case localOnly

    public init(_ status: SyncStatus?, _ activity: SyncActivity) {
        guard let status, status.isRepository, status.upstream != nil else {
            self = .localOnly
            return
        }
        let waiting = Int(status.ahead)
        self =
            switch activity {
            case .syncing: .syncing
            case .offline: .offline(waiting: waiting)
            case .conflict: .conflict
            case .failed: .failed
            case .idle: waiting > 0 ? .toSend(waiting) : .upToDate
            }
    }
}

/// Changes that came from the remote, made on another device or by someone
/// else.
public struct SyncNews: Equatable, Sendable {
    public let commits: [Commit]
    public let at = Date.now

    public var received: Int { commits.count }
}

extension [Space] {
    /// The folders with their own repository, by name. The store itself, "",
    /// is not one of them.
    public var folders: [String] { map(\.folder).filter { !$0.isEmpty } }

    /// The space a folder or an entry belongs to: "" for the store itself.
    public func space(of path: String) -> String {
        folders.first { FolderTree.contains($0, path) } ?? ""
    }

    public func status(of folder: String) -> SyncStatus? {
        first { $0.folder == folder }?.status
    }

    /// Every repository as one. Nil until the store was read. The counts add
    /// up; `lastSync` is the oldest: since when all is known.
    public var status: SyncStatus? {
        guard var whole = first?.status else { return nil }
        for status in dropFirst().map(\.status) {
            whole.upstream = whole.upstream ?? status.upstream
            whole.ahead += status.ahead
            whole.behind += status.behind
            whole.uncommitted += status.uncommitted
        }
        whole.lastSync = map(\.status).filter { $0.upstream != nil }.compactMap(\.lastSync).min()
        return whole
    }
}

/// "team" for "git@github.com:acme/pass-team.git": the name a space takes
/// here, without the "pass-" Chjave puts in front of its repositories.
public func spaceName(for address: String) -> String {
    var name = address.nonBlank?.split { "/:".contains($0) }.last.map(String.init) ?? ""
    if name.hasSuffix(".git") { name.removeLast(4) }
    if name.hasPrefix("pass-") { name.removeFirst(5) }
    return name
}

extension SpaceKeys {
    /// How many keys wait for the person: those who ask to read, and those to
    /// check before anything can be written.
    public var waiting: Int { requests.count + toCheck.count }
}
