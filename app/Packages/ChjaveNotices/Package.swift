// swift-tools-version: 6.0
import PackageDescription

// Telling the person something while they look elsewhere, through the
// notifications of the system.
//
// Two layers, so nothing asks macOS anything while it is being tested:
//   - NoticeCenter: who shows a notice. The system, or a list in memory.
//   - Notices: the rules, the same for every subject. Each one is off until
//     the person turns it on, and only then is macOS asked for permission.
//
// It knows nothing of what Chjave has to say: the app words each notice.
// Tested on its own with `swift test`.
let package = Package(
    name: "ChjaveNotices",
    platforms: [.macOS(.v15), .iOS(.v18)],
    products: [
        .library(name: "ChjaveNotices", targets: ["ChjaveNotices"])
    ],
    targets: [
        .target(name: "ChjaveNotices"),
        .testTarget(name: "ChjaveNoticesTests", dependencies: ["ChjaveNotices"]),
    ]
)
