// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "KibannoApple",
    platforms: [
        .iOS(.v17),
        .macOS(.v14),
    ],
    products: [
        .library(name: "KibannoProtocol", targets: ["KibannoProtocol"]),
        .library(name: "KibannoShell", targets: ["KibannoShell"]),
    ],
    targets: [
        .target(
            name: "KibannoProtocol",
            path: "Sources/KibannoProtocol"
        ),
        .target(
            name: "KibannoShell",
            dependencies: ["KibannoProtocol"],
            path: "Sources/KibannoShell"
        ),
        .testTarget(
            name: "KibannoProtocolTests",
            dependencies: ["KibannoProtocol"],
            path: "Tests/KibannoProtocolTests"
        ),
    ],
    swiftLanguageModes: [.v6]
)
