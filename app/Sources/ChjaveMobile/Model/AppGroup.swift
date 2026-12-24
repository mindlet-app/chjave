import Foundation

/// What the app shares with its AutoFill extension: a folder, a few settings
/// and two items of the keychain. iOS lets nothing else read them.
///
/// A build signed without the group still works: it keeps everything to
/// itself, as before, and AutoFill then has nothing to fill.
enum AppGroup {
    static let id = "group.app.mindlet.chjave"

    static let container: URL? = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: id)

    static var isAvailable: Bool { container != nil }
}
