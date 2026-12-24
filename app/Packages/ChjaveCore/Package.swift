// swift-tools-version: 6.0
import PackageDescription

// The Rust core, as a Swift package.
//
// Two pieces, both produced by scripts/build-core.sh:
//   - ChjaveFFI: the compiled Rust library, wrapped in an XCFramework.
//   - ChjaveCore: the generated Swift file that calls into it.
// The apps only ever `import ChjaveCore`.
let package = Package(
    name: "ChjaveCore",
    platforms: [.macOS(.v15), .iOS(.v18)],
    products: [
        .library(name: "ChjaveCore", targets: ["ChjaveCore"])
    ],
    targets: [
        .binaryTarget(name: "ChjaveFFI", path: "ChjaveFFI.xcframework"),
        .target(
            name: "ChjaveCore",
            dependencies: ["ChjaveFFI"],
            // What libgit2, inside the Rust library, takes from the system:
            // zlib for its objects, iconv for file names, Security for HTTPS.
            linkerSettings: [
                .linkedLibrary("z"),
                .linkedLibrary("iconv"),
                .linkedFramework("Security"),
                .linkedFramework("CoreFoundation"),
            ]
        ),
        .testTarget(name: "ChjaveCoreTests", dependencies: ["ChjaveCore"]),
    ]
)
