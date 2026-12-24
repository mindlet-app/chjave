import ChjaveCore
import Foundation

/// A change of the history, said as a sentence: "Password, username
/// changed", "Renamed from perso/github". From the commit message, as the
/// core reads it: never a value.
func sentence(for commit: Commit) -> String {
    let change = describeChange(commit: commit)
    switch change.kind {
    case .added:
        return String(localized: "Created")
    case .edited:
        let fields = change.fields.compactMap(Field.init(rawValue:))
        guard !fields.isEmpty else { return String(localized: "Changed") }
        let names = fields.map(\.title).formatted(.list(type: .and))
        return String(localized: "Changed: \(names)")
    case .removed:
        return String(localized: "Deleted")
    case .renamed:
        return String(localized: "Renamed from \(change.previous)")
    case .restored:
        return String(localized: "An old version restored")
    case .settled:
        return String(localized: "Conflict settled")
    case .imported:
        return String(localized: "Imported")
    case .shared:
        return String(localized: "Shared with \(change.previous)")
    case .unshared:
        return String(localized: "\(change.previous) taken off")
    case .opened:
        return String(localized: "Became a shared space")
    case .joined:
        return String(localized: "\(change.previous.isEmpty ? commit.author : change.previous) joined")
    case .left:
        return String(localized: "Taken off a device")
    case .other:
        return commit.message.split(separator: "\n").first.map(String.init) ?? ""
    }
}

/// The entry a change is about, when the sentence needs it said.
func subject(of commit: Commit) -> String? {
    let change = describeChange(commit: commit)
    switch change.kind {
    case .other, .imported: return nil
    default: return change.path.isEmpty ? nil : change.path
    }
}
