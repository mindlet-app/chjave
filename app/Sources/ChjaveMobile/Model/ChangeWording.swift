import ChjaveCore
import ChjaveKit
import Foundation

extension Commit {
    /// A change of the history, said as a sentence: "Password, username
    /// changed", "Renamed from perso/github". From the commit message, as the
    /// core reads it: never a value.
    var sentence: String { describeChange(commit: self).sentence(in: self) }
}

extension Change {
    func sentence(in commit: Commit) -> String {
        switch kind {
        case .added:
            return String(localized: "Created")
        case .edited:
            let fields = self.fields.compactMap(EntryField.init)
            guard !fields.isEmpty else { return String(localized: "Changed") }
            let names = fields.map(\.title).formatted(.list(type: .and))
            return String(localized: "Changed: \(names)")
        case .removed:
            return String(localized: "Deleted")
        case .renamed:
            return String(localized: "Renamed from \(previous)")
        case .restored:
            return String(localized: "An old version restored")
        case .settled:
            return String(localized: "Conflict settled")
        case .imported:
            return String(localized: "Imported")
        case .shared:
            return String(localized: "Shared with \(previous)")
        case .unshared:
            return String(localized: "\(previous) taken off")
        case .opened:
            return String(localized: "Became a shared space")
        case .joined:
            return String(localized: "\(previous.isEmpty ? commit.author : previous) joined")
        case .left:
            return String(localized: "Taken off a device")
        case .fileAdded:
            return String(localized: "Added \(fileNames)")
        case .fileReplaced:
            return String(localized: "Replaced \(fileNames)")
        case .fileRemoved:
            return String(localized: "Deleted \(fileNames)")
        case .fileRenamed:
            return String(localized: "Renamed \(previous) to \(fileNames)")
        case .other:
            return commit.message.split(separator: "\n").first.map(String.init) ?? ""
        }
    }

    /// The files it is about: "contract.pdf and codes.txt".
    private var fileNames: String { fields.formatted(.list(type: .and)) }

    /// The entry it is about, when the sentence needs it said.
    var subject: String? {
        [.other, .imported].contains(kind) ? nil : path.nonBlank
    }
}
