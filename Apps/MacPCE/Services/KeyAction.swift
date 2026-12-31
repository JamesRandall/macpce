import PceKit
import Foundation
#if os(macOS)
import Carbon.HIToolbox
#endif

/// What a key does.
enum KeyAction: String, CaseIterable, Identifiable, Codable {
    case up, down, left, right, i, ii, iii, iv, v, vi, run, select
    var id: String { rawValue }
    var button: PadButtons { PadButtons(name: rawValue)! }
    var name: String {
        switch self {
        case .up, .down, .left, .right: "D-pad \(rawValue)"
        case .run, .select: rawValue.capitalized
        default: "Button \(rawValue.uppercased())"
        }
    }

    /// Two rows of three, as they are on a six-button pad, but with I and II where they're easiest found.
    static let standard: [UInt16: KeyAction] = {
        let l: [(Int, KeyAction)] = [
            (kVK_UpArrow, .up), (kVK_DownArrow, .down), (kVK_LeftArrow, .left), (kVK_RightArrow, .right), (kVK_ANSI_Z, .ii), (kVK_ANSI_X, .i),
            (kVK_ANSI_C, .iii), (kVK_ANSI_A, .iv), (kVK_ANSI_S, .v), (kVK_ANSI_D, .vi), (kVK_Return, .run), (kVK_Space, .select),
        ]
        return Dictionary(uniqueKeysWithValues: l.map { (UInt16($0.0), $0.1) })
    }()

    static func load() -> [UInt16: KeyAction] {
        guard let d = AppSettings.store.data(forKey: "keyMap"), let m = try? JSONDecoder().decode([UInt16: KeyAction].self, from: d) else { return standard }
        return m
    }
    static func save(_ m: [UInt16: KeyAction]) { AppSettings.store.set(try? JSONEncoder().encode(m), forKey: "keyMap") }
}
