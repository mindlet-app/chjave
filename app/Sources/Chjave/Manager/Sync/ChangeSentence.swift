import ChjaveCore
import Foundation

/// A change of the history, said as a person would: "You changed the
/// password of societe/ovh". Never a value.
enum ChangeSentence {
    /// A commit Chjave did not write keeps its own words.
    static func text(of commit: Commit, change: Change, isMine: Bool) -> String {
        let name = Formats.name(of: commit.author)
        let fields = ListFormatter.localizedString(byJoining: change.fields.compactMap(Self.field))
        let files = ListFormatter.localizedString(byJoining: change.fields)
        let resource: LocalizedStringResource
        switch (change.kind, isMine) {
        case (.added, true): resource = .journalYouAdded(path: change.path)
        case (.added, false): resource = .journalOtherAdded(name: name, path: change.path)
        case (.removed, true): resource = .journalYouRemoved(path: change.path)
        case (.removed, false): resource = .journalOtherRemoved(name: name, path: change.path)
        case (.renamed, true): resource = .journalYouRenamed(previous: change.previous, path: change.path)
        case (.renamed, false):
            resource = .journalOtherRenamed(name: name, previous: change.previous, path: change.path)
        case (.edited, true):
            resource =
                fields.isEmpty
                ? .journalYouEditedPlain(path: change.path) : .journalYouEdited(fields: fields, path: change.path)
        case (.edited, false):
            resource =
                fields.isEmpty
                ? .journalOtherEditedPlain(name: name, path: change.path)
                : .journalOtherEdited(name: name, fields: fields, path: change.path)
        case (.restored, true): resource = .journalYouRestored(fields: fields, path: change.path)
        case (.restored, false): resource = .journalOtherRestored(name: name, fields: fields, path: change.path)
        case (.settled, true): resource = .journalYouSettled(path: change.path)
        case (.settled, false): resource = .journalOtherSettled(name: name, path: change.path)
        // The path of an import is how many entries it brought.
        case (.imported, true): resource = .journalYouImported(count: Int(change.path) ?? 0)
        case (.imported, false): resource = .journalOtherImported(name: name, count: Int(change.path) ?? 0)
        case (.shared, true): resource = .journalYouShared(folder: Self.folder(change.path), person: change.previous)
        case (.shared, false):
            resource = .journalOtherShared(name: name, folder: Self.folder(change.path), person: change.previous)
        case (.unshared, true): resource = .journalYouUnshared(person: change.previous, folder: Self.folder(change.path))
        case (.unshared, false):
            resource = .journalOtherUnshared(name: name, person: change.previous, folder: Self.folder(change.path))
        case (.opened, true): resource = .journalYouOpened(folder: change.path)
        case (.opened, false): resource = .journalOtherOpened(name: name, folder: change.path)
        case (.joined, true): resource = .journalYouJoined(folder: change.path)
        case (.joined, false): resource = .journalOtherJoined(name: name, folder: change.path)
        case (.left, true): resource = .journalYouLeft(folder: change.path)
        case (.left, false): resource = .journalOtherLeft(name: name, folder: change.path)
        case (.fileAdded, true): resource = .journalYouFileAdded(files: files, path: change.path)
        case (.fileAdded, false): resource = .journalOtherFileAdded(name: name, files: files, path: change.path)
        case (.fileReplaced, true): resource = .journalYouFileReplaced(files: files, path: change.path)
        case (.fileReplaced, false): resource = .journalOtherFileReplaced(name: name, files: files, path: change.path)
        case (.fileRemoved, true): resource = .journalYouFileRemoved(files: files, path: change.path)
        case (.fileRemoved, false): resource = .journalOtherFileRemoved(name: name, files: files, path: change.path)
        case (.fileRenamed, true):
            resource = .journalYouFileRenamed(previous: change.previous, file: files, path: change.path)
        case (.fileRenamed, false):
            resource = .journalOtherFileRenamed(name: name, previous: change.previous, file: files, path: change.path)
        case (.other, _): return commit.message.split(separator: "\n").first.map(String.init) ?? ""
        }
        return String(localized: resource)
    }

    /// "clients/", or "/" for the whole store.
    private static func folder(_ path: String) -> String {
        path == "/" ? "/" : path + "/"
    }

    private static func field(_ name: String) -> String? {
        switch name {
        case "password": String(localized: .journalFieldPassword)
        case "username": String(localized: .journalFieldUsername)
        case "url": String(localized: .journalFieldUrl)
        case "otp": String(localized: .journalFieldOtp)
        case "notes": String(localized: .journalFieldNotes)
        case "env": String(localized: .journalFieldEnv)
        case "expires": String(localized: .journalFieldExpires)
        default: nil
        }
    }
}

extension Change {
    /// True when a file of the entry changed, and not the entry.
    var isAboutFiles: Bool {
        [.fileAdded, .fileReplaced, .fileRemoved, .fileRenamed].contains(kind)
    }
}
