import Foundation
import Observation
import PceKit

/// What Settings remembers.
@MainActor @Observable
final class AppSettings {
    static let shared = AppSettings()
    /// Self-tests keep their settings (and files) apart from the user's.
    nonisolated static let selfTestFolder: URL? = ProcessInfo.processInfo.environment["MACPCE_SELFTEST"].map { URL(fileURLWithPath: $0) }
    nonisolated static var isSelfTest: Bool { selfTestFolder != nil }
    nonisolated(unsafe) static let store: UserDefaults = {
        #if os(Linux)
        guard isSelfTest else { return KeptDefaults(suiteName: nil)! }
        #else
        guard isSelfTest else { return .standard }
        #endif
        let d = UserDefaults(suiteName: "com.accidentalfish.macpce.selftest")!
        d.removePersistentDomain(forName: "com.accidentalfish.macpce.selftest")
        return d
    }()
    /// Application Support/MacPCE.
    nonisolated static let folder: URL = {
        let base = selfTestFolder?.appendingPathComponent("Support")
            ?? URL.applicationSupportDirectory.appendingPathComponent("MacPCE")
        try? FileManager.default.createDirectory(at: base, withIntermediateDirectories: true)
        return base
    }()
    nonisolated static func folder(_ name: String) -> URL {
        let u = folder.appendingPathComponent(name)
        try? FileManager.default.createDirectory(at: u, withIntermediateDirectories: true)
        return u
    }

    private static func get<T>(_ key: String, _ or: T) -> T { store.object(forKey: key) as? T ?? or }
    private static func set(_ key: String, _ v: Any?) { store.set(v, forKey: key) }

    var displayStyle = DisplayStyle(rawValue: get("displayStyle", "")) ?? .crt { didSet { Self.set("displayStyle", displayStyle.rawValue) } }
    /// Dots as wide as they're tall, and not as a television has them.
    var squarePixels = get("squarePixels", false) { didSet { Self.set("squarePixels", squarePixels) } }
    var volume = get("volume", 0.8) { didSet { Self.set("volume", volume) } }
    var muted = get("muted", false) { didSet { Self.set("muted", muted) } }
    /// Where the console was sold, and which it is: "auto" goes by the game.
    var region = get("region", "auto") { didSet { Self.set("region", region) } }
    var console = get("console", "auto") { didSet { Self.set("console", console) } }
    var arcadeCard = get("arcadeCard", true) { didSet { Self.set("arcadeCard", arcadeCard) } }
    /// A System Card's file name in its folder; empty is ours.
    var systemCard = get("systemCard", "") { didSet { Self.set("systemCard", systemCard) } }
    var setup: Setup { Setup(region: region, console: console, system: systemURL?.path, arcade: arcadeCard) }
    var rewindEnabled = get("rewind", true) { didSet { Self.set("rewind", rewindEnabled) } }
    var pauseInBackground = get("pauseInBackground", false) { didSet { Self.set("pauseInBackground", pauseInBackground) } }
    var servesAgents = get("servesAgents", true) { didSet { Self.set("servesAgents", servesAgents) } }
    /// What's in each port of the multitap: if only the first has anything in, there isn't one.
    var ports: [PortDevice] = (0..<Pce.ports).map { PortDevice(rawValue: UInt8(clamping: get("port\($0)", $0 < 2 ? 1 : 0))) ?? .pad } {
        didSet { for (i, p) in ports.enumerated() { Self.set("port\(i)", Int(p.rawValue)) } }
    }
    var mouseSpeed = get("mouseSpeed", 1.0) { didSet { Self.set("mouseSpeed", mouseSpeed) } }
    var recentGames: [String] = get("recentGames", []) { didSet { Self.set("recentGames", recentGames) } }
    var keyMap: [UInt16: KeyAction] = KeyAction.load() { didSet { KeyAction.save(keyMap) } }

    func remember(_ game: URL) {
        recentGames = Array(([game.path] + recentGames.filter { $0 != game.path }).prefix(12))
    }

    // MARK: System Cards

    static var systemFolder: URL { folder("System Cards") }
    struct SystemCard: Identifiable, Hashable { let file: String, name: String; var id: String { file } }
    var systemCards: [SystemCard] {
        let files = (try? FileManager.default.contentsOfDirectory(at: Self.systemFolder, includingPropertiesForKeys: nil)) ?? []
        return files.compactMap { u in (try? Self.look(u)).map { SystemCard(file: u.lastPathComponent, name: $0) } }.sorted { $0.name < $1.name }
    }
    /// The one that's been chosen, if it's still there.
    var systemURL: URL? {
        guard !systemCard.isEmpty else { return nil }
        let u = Self.systemFolder.appendingPathComponent(systemCard)
        return FileManager.default.fileExists(atPath: u.path) ? u : nil
    }
    /// What a System Card's called, if it is one.
    private static func look(_ u: URL) throws -> String {
        guard let r = try Pce.command("system", ["path": u.path]) as? JSON, r["valid"] as? Bool == true else { throw PceError("“\(u.lastPathComponent)” isn’t a System Card.") }
        return r["name"] as? String ?? u.lastPathComponent
    }
    /// Keeps a copy of a System Card, and uses it.
    func addSystemCard(_ u: URL) throws {
        _ = try Self.look(u)
        let to = Self.systemFolder.appendingPathComponent(u.lastPathComponent)
        if to.standardizedFileURL != u.standardizedFileURL {
            try? FileManager.default.removeItem(at: to)
            try FileManager.default.copyItem(at: u, to: to)
        }
        systemCard = u.lastPathComponent
    }

    /// Something that comes with the app: in its Resources, or in the source tree's.
    nonisolated static func resource(_ name: String) -> URL? {
        #if os(Linux)
        Files.shared(name, source: "resources/" + name)
        #else
        [Bundle.main.resourceURL, URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../resources").standardized]
            .compactMap { $0?.appendingPathComponent(name) }.first { FileManager.default.fileExists(atPath: $0.path) }
        #endif
    }
}

enum DisplayStyle: String, CaseIterable, Identifiable {
    case sharp, smooth, crt
    var id: Self { self }
    var name: String {
        switch self {
        case .sharp: "Sharp Pixels"
        case .smooth: "Smooth"
        case .crt: "CRT"
        }
    }
}
