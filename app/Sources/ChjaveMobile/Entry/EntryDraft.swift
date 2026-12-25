import ChjaveCore
import ChjaveKit

/// An entry being written: where it goes, in two parts, and its fields. What
/// the form does not show (the variable and the expiry of a developer secret)
/// is kept as it was.
struct EntryDraft: Equatable {
    var folder: String
    var name = ""
    var fields = SecretDraft()

    /// A new entry, in `folder`.
    init(folder: String = "") {
        self.folder = folder
    }

    /// An entry as it is today.
    init(path: String, secret: SecretData) {
        folder = FolderTree.parent(of: path)
        name = FolderTree.name(of: path)
        fields = SecretDraft(secret)
    }

    /// "mindlet/github": the folder and the name, without stray slashes or
    /// spaces.
    var path: String { FolderTree.join(FolderTree.trimmed(folder), FolderTree.trimmed(name)) }
    var isNamed: Bool { !FolderTree.trimmed(name).isEmpty }
    var secret: SecretData { fields.secret(for: path) }
}
