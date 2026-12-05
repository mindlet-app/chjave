// swift-tools-version: 6.0
import PackageDescription

// The assistant that helps file an entry: a sentence in, a place and its
// fields out.
//
// Two layers, so a new provider is one file:
//   - AssistantProvider: one service that runs a model (Anthropic first).
//     It only knows how to send instructions and get back JSON that
//     follows a schema.
//   - Filer: the task itself, the same for every provider. It decides what
//     is sent, following the person's choice, and checks what comes back.
//
// Pure Swift and Foundation: no interface, no Keychain, tested on its own
// with `swift test`.
let package = Package(
    name: "ChjaveAssistant",
    platforms: [.macOS(.v15), .iOS(.v18)],
    products: [
        .library(name: "ChjaveAssistant", targets: ["ChjaveAssistant"])
    ],
    targets: [
        .target(name: "ChjaveAssistant"),
        .testTarget(name: "ChjaveAssistantTests", dependencies: ["ChjaveAssistant"]),
    ]
)
