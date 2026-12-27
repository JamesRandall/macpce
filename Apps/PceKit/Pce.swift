import CPce
import Foundation

public typealias JSON = [String: Any]

public struct PceError: LocalizedError, Sendable {
    public let message: String
    public init(_ message: String) { self.message = message }
    public var errorDescription: String? { message }
}

public struct Picture: Sendable {
    /// 270, 360 or 540 across, by how fast the dots are, and 242 down: the edges as well.
    public var width = 270, height = 242
    /// RGBA, a byte each.
    public var pixels = [UInt32](repeating: 0xFF00_0000, count: 270 * 242)
    public var number: UInt64 = 0
    public init() {}

    /// Its shape on a television, which is the same however many dots there are across.
    public var aspect: Double { 270 * (8.0 / 7) / Double(height) }
}

/// How a console's to be set up. What isn't said is left to whoever's asked.
public struct Setup: Sendable, Equatable {
    /// "auto", "america" or "japan"
    public var region: String?
    /// "auto", which goes by the game, "pcengine" or "supergrafx"
    public var console: String?
    /// The file of a System Card, for discs: without one, the free one that comes with MacPCE's used.
    public var system: String?
    /// There's an Arcade Card with it.
    public var arcade: Bool?
    public init(region: String? = nil, console: String? = nil, system: String? = nil, arcade: Bool? = nil) {
        (self.region, self.console, self.system, self.arcade) = (region, console, system, arcade)
    }
    /// From an agent's or an editor's arguments.
    public init(_ j: JSON) { self.init(region: j["region"] as? String, console: j["console"] as? String, system: j["system"] as? String, arcade: j["arcade"] as? Bool) }
    public func or(_ o: Setup) -> Setup { Setup(region: region ?? o.region, console: console ?? o.console, system: system ?? o.system, arcade: arcade ?? o.arcade) }
    var json: JSON {
        var j: JSON = ["region": region ?? "auto", "console": console ?? "auto", "arcade": arcade ?? true]
        if let system { j["system"] = system }
        return j
    }
}

/// What a controller port has in it.
public enum PortDevice: UInt8, CaseIterable, Sendable, Codable, Identifiable {
    case none, pad, mouse, pad6
    public var id: Self { self }
    /// As the core calls it.
    public var word: String { ["none", "pad", "mouse", "pad6"][Int(rawValue)] }
    public var name: String { ["Nothing", "Two-Button Pad", "Mouse", "Six-Button Pad"][Int(rawValue)] }
}

/// A controller's buttons, as the core numbers them.
public struct PadButtons: OptionSet, Sendable, Hashable, Codable {
    public let rawValue: UInt16
    public init(rawValue: UInt16) { self.rawValue = rawValue }
    public static let names = ["up", "right", "down", "left", "i", "ii", "select", "run", "iii", "iv", "v", "vi"]
    public init?(name: String) {
        guard let i = Self.names.firstIndex(of: name.lowercased()) else { return nil }
        self.init(rawValue: 1 << UInt16(i))
    }
    public static let up = PadButtons(rawValue: 1), right = PadButtons(rawValue: 2), down = PadButtons(rawValue: 4), left = PadButtons(rawValue: 8)
    public static let i = PadButtons(rawValue: 0x10), ii = PadButtons(rawValue: 0x20), select = PadButtons(rawValue: 0x40), run = PadButtons(rawValue: 0x80)
    public static let iii = PadButtons(rawValue: 0x100), iv = PadButtons(rawValue: 0x200), v = PadButtons(rawValue: 0x400), vi = PadButtons(rawValue: 0x800)
    /// The mouse's four.
    public static let mouseNames = ["left", "right", "select", "run"]
    public static let mouseLeft = PadButtons(rawValue: 1), mouseRight = PadButtons(rawValue: 2), mouseSelect = PadButtons(rawValue: 4), mouseRun = PadButtons(rawValue: 8)
}

public struct PadState: Sendable, Equatable {
    public var kind = PortDevice.pad
    public var buttons: PadButtons = []
    /// How far a mouse has moved since last time.
    public var dx = 0, dy = 0
    public init(kind: PortDevice = .pad, buttons: PadButtons = [], dx: Int = 0, dy: Int = 0) {
        (self.kind, self.buttons, self.dx, self.dy) = (kind, buttons, dx, dy)
    }
}

/// A console with a game in: the Rust core's session. Not thread-safe: use it from one thread at a time.
public final class Pce: @unchecked Sendable {
    public enum Stop: Int32 { case ran, frame, debugger }
    public static let soundRate = Double(PCE_SOUND_RATE)
    public static let thumbnailSize = (width: Int(PCE_THUMB_WIDTH), height: Int(PCE_THUMB_HEIGHT))
    public static let regions = ["auto", "america", "japan"], consoles = ["auto", "pcengine", "supergrafx"]
    /// Players there can be, with a multitap.
    public static let ports = 5

    private let s: OpaquePointer
    /// Its clocks, a second: they're what time's counted in.
    public let hz: Double
    public let refreshRate: Double

    /// A HuCard's ROM, a disc, or a program's source, which is assembled.
    public init(path: String, setup: Setup = Setup()) throws {
        var error: UnsafeMutablePointer<CChar>?
        let json = String(decoding: try JSONSerialization.data(withJSONObject: setup.json.merging(["path": path]) { $1 }), as: UTF8.self)
        guard let made = pce_new(json, &error) else { throw PceError(Self.take(error) ?? "The console couldn’t start.") }
        s = made
        hz = pce_hz(made)
        refreshRate = pce_refresh_rate(made)
    }

    deinit { pce_free(s) }

    private static func take(_ p: UnsafeMutablePointer<CChar>?) -> String? {
        guard let p else { return nil }
        defer { pce_string_free(p) }
        return String(cString: p)
    }

    public func run(clocks: UInt64) -> Stop { Stop(rawValue: pce_run(s, clocks)) ?? .ran }
    public var now: UInt64 { pce_now(s) }
    /// The program's gone wrong: it's running where there's nothing.
    public var isCrashed: Bool { pce_crashed(s) }

    /// Sectors read from the disc, ever.
    public var discReads: UInt64 { pce_disc_reads(s) }

    public func picture() -> Picture {
        var p = Picture(), w: UInt32 = 0, h: UInt32 = 0
        guard let px = pce_frame(s, &w, &h, &p.number), w > 0, h > 0 else { return p }
        p.width = Int(w); p.height = Int(h)
        p.pixels = Array(UnsafeBufferPointer(start: px, count: p.width * p.height))
        return p
    }

    /// Video memory as a picture: "tiles", "map", "sprites", "sprite", "palette" or "screen".
    public func picture(of what: String, _ arguments: JSON = [:]) -> (width: Int, height: Int, pixels: [UInt32])? {
        guard let json = try? JSONSerialization.data(withJSONObject: arguments) else { return nil }
        var w: UInt32 = 0, h: UInt32 = 0, n = 0
        guard let p = pce_picture(s, what, String(decoding: json, as: UTF8.self), &w, &h, &n) else { return nil }
        defer { pce_bytes_free(p, n) }
        let px = [UInt32](unsafeUninitializedCapacity: n / 4) { b, count in
            memcpy(b.baseAddress!, p, n / 4 * 4)
            count = n / 4
        }
        return (Int(w), Int(h), px)
    }

    /// 48 kHz, left and right.
    public func takeAudio(_ buffer: inout [Int16]) -> Int {
        buffer.withUnsafeMutableBufferPointer { pce_audio(s, $0.baseAddress, $0.count) }
    }

    public func input(port: Int, _ p: PadState) {
        pce_input(s, UInt32(port), p.kind.rawValue, p.buttons.rawValue, Int16(clamping: p.dx), Int16(clamping: p.dy))
    }

    // MARK: Commands

    private static func command(_ s: OpaquePointer?, _ name: String, _ arguments: JSON) throws -> Any {
        let json = try JSONSerialization.data(withJSONObject: arguments)
        let reply = take(pce_command(s, name, String(decoding: json, as: UTF8.self))) ?? "{}"
        let r = try JSONSerialization.jsonObject(with: Data(reply.utf8)) as? JSON ?? [:]
        if let e = r["error"] as? String { throw PceError(e) }
        return r["ok"] ?? NSNull()
    }

    @discardableResult
    public func command(_ name: String, _ arguments: JSON = [:]) throws -> Any { try Self.command(s, name, arguments) }
    public func object(_ name: String, _ arguments: JSON = [:]) -> JSON { (try? command(name, arguments)) as? JSON ?? [:] }
    public func list(_ name: String, _ arguments: JSON = [:]) -> [JSON] { (try? command(name, arguments)) as? [JSON] ?? [] }
    /// The few commands that don't need a console: "look", "build", "system", "buttons".
    @discardableResult
    public static func command(_ name: String, _ arguments: JSON = [:]) throws -> Any { try command(nil, name, arguments) }

    /// Memory as the processor sees it, but without setting anything off.
    public func peek(_ address: UInt32, _ count: Int) -> [UInt8] {
        var b = [UInt8](repeating: 0, count: count)
        pce_peek(s, address, &b, count)
        return b
    }
    @discardableResult
    public func poke(_ address: UInt32, _ bytes: [UInt8]) -> Bool { pce_poke(s, address, bytes, bytes.count) }

    /// Somewhere in memory as people write it: which 8K of all there is, and where the processor finds it. Other numbers are just hex.
    public static func hex(_ v: Any?) -> String {
        let n = UInt32(truncatingIfNeeded: (v as? NSNumber)?.int64Value ?? 0)
        return n >> 24 == 1 ? String(format: "%02X:%04X", n >> 13 & 0xFF, (n >> 21 & 7) << 13 | n & 0x1FFF) : String(format: "$%04X", n)
    }

    // MARK: States, and what's kept

    private func data(_ get: (UnsafeMutablePointer<Int>) -> UnsafeMutablePointer<UInt8>?) -> Data {
        var n = 0
        guard let p = get(&n) else { return Data() }
        defer { pce_bytes_free(p, n) }
        return Data(bytes: p, count: n)
    }
    public func saveState() -> Data { data { pce_save_state(s, $0) } }
    public func loadState(_ d: Data) throws {
        let e = d.withUnsafeBytes { pce_load_state(s, $0.bindMemory(to: UInt8.self).baseAddress, $0.count) }
        if let e = Self.take(e) { throw PceError(e) }
    }
    /// Backup memory, where games are saved: empty if nothing has been.
    public var ram: Data { data { pce_ram(s, $0) } }
    @discardableResult
    public func loadRAM(_ d: Data) -> Bool {
        d.withUnsafeBytes { pce_load_ram(s, $0.bindMemory(to: UInt8.self).baseAddress, $0.count) }
    }

    public func thumbnail(_ index: Int) -> (at: UInt64, pixels: [UInt32]) {
        var p = [UInt32](repeating: 0, count: Self.thumbnailSize.width * Self.thumbnailSize.height)
        return (pce_thumbnail(s, index, &p), p)
    }
}
