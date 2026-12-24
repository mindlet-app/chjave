/// One thing to tell the person: a title, a sentence, and what a click opens.
///
/// A notice stays on screen, on the lock screen and in Notification Center,
/// where anybody near the Mac can read it. It holds names and dates only,
/// never a secret.
public struct Notice: Equatable, Sendable {
    /// What it is about: "expiry/aurore/prod/stripe". A notice takes the
    /// place of the one before with the same id, and "once a day" is
    /// counted by id.
    public let id: String
    public let title: String
    public let body: String
    /// Given back when the notice is clicked: the path of an entry.
    public let target: String?

    public init(id: String, title: String, body: String, target: String? = nil) {
        self.id = id
        self.title = title
        self.body = body
        self.target = target
    }
}

/// A subject the person can turn on or off, apart from the others. The app
/// names its own: `extension Topic { static let expiry = Topic("expiry") }`.
public struct Topic: Hashable, Sendable {
    /// Kept in the preferences: it must not change.
    public let name: String

    public init(_ name: String) {
        self.name = name
    }
}
