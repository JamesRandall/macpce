// swift-tools-version: 6.2
import PackageDescription

// The core is Rust: scripts/build-core.sh makes build/lib/libpce.a first
// (scripts/build-app.sh does everything).
let package = Package(
    name: "MacPCE",
    platforms: [.macOS(.v26)],
    products: [
        .executable(name: "macpce-mcp", targets: ["macpce-mcp"]),
        .executable(name: "MacPCE", targets: ["MacPCE"]),
    ],
    dependencies: [
        .package(url: "https://github.com/sparkle-project/Sparkle", from: "2.6.0"),
    ],
    targets: [
        .systemLibrary(name: "CPce", path: "ffi/include"),
        .target(name: "PceKit", dependencies: ["CPce"], path: "Apps/PceKit",
                linkerSettings: [.unsafeFlags(["-L\(Context.packageDirectory)/build/lib"])]),
        .target(name: "PceAgent", dependencies: ["PceKit"], path: "Tools/PceAgent"),
        .executableTarget(name: "macpce-mcp", dependencies: ["PceAgent"], path: "Tools/macpce-mcp"),
        .executableTarget(
            name: "MacPCE",
            dependencies: ["PceKit", "PceAgent", .product(name: "Sparkle", package: "Sparkle")],
            path: "Apps/MacPCE",
            exclude: ["Info.plist", "Resources"],
            // Sparkle.framework is embedded in Contents/Frameworks.
            linkerSettings: [.unsafeFlags(["-Xlinker", "-rpath", "-Xlinker", "@executable_path/../Frameworks"])]
        ),
        .testTarget(name: "PceAgentTests", dependencies: ["PceAgent"], path: "Tests/PceAgentTests"),
    ],
    swiftLanguageModes: [.v5]
)
