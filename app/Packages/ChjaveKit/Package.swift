// swift-tools-version: 6.0
import PackageDescription

// What the Mac app, the iPhone app and AutoFill have in common, above the
// Rust core: the vault as a screen sees it, and the rules of the apps.
//
//   - Vault:   the one model of the store. The only door to `Vault`, the
//              Rust object; every call runs off the main thread.
//   - Entry:   the fields of an entry, the form that edits them, the
//              generator, the expiry of a key.
//   - Folder:  the folders, which only exist as parts of entry names.
//   - Sync:    how a sync goes, the journal, a conflict to settle.
//   - Work:    small tools every model needs: work that can fail, a secret
//              that hides by itself.
//
// No interface and no words for a person: each app says things its own way.
// Tested on its own with `swift test`.
let package = Package(
    name: "ChjaveKit",
    platforms: [.macOS(.v15), .iOS(.v18)],
    products: [
        .library(name: "ChjaveKit", targets: ["ChjaveKit"])
    ],
    dependencies: [
        .package(path: "../ChjaveCore")
    ],
    targets: [
        .target(name: "ChjaveKit", dependencies: ["ChjaveCore"]),
        .testTarget(name: "ChjaveKitTests", dependencies: ["ChjaveKit"]),
    ]
)
