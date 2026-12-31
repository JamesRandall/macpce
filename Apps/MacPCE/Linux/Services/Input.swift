import PceKit
import CGtk
import CSDL3
import Foundation
import Observation

/// The keyboard and the computer's game controllers (through SDL), as the console's pads, up to five of them.
@MainActor @Observable
final class InputCenter {
    static let shared = InputCenter()
    @ObservationIgnored private var keys: Set<UInt16> = []
    @ObservationIgnored private weak var host: EmulatorHost?
    @ObservationIgnored private var pads: [(id: SDL_JoystickID, pad: OpaquePointer)] = []
    /// What the controllers call themselves.
    private(set) var names: [String] = []

    @ObservationIgnored private var mouseButtons: PadButtons = []

    private init() {
        guard SDL.controllers else { return }
        // SDL's events, looked for often enough for a controller.
        g_timeout_add(8, { _ in MainActor.assumeIsolated { InputCenter.shared.look() }; return 1 }, nil)
    }

    private func look() {
        var e = SDL_Event(), changed = false
        while SDL_PollEvent(&e) {
            switch SDL_EventType(rawValue: e.type) {
            case SDL_EVENT_GAMEPAD_ADDED:
                if let p = SDL_OpenGamepad(e.gdevice.which) { pads.append((e.gdevice.which, p)) }
                refresh()
            case SDL_EVENT_GAMEPAD_REMOVED:
                if let i = pads.firstIndex(where: { $0.id == e.gdevice.which }) { SDL_CloseGamepad(pads.remove(at: i).pad) }
                refresh()
            case SDL_EVENT_GAMEPAD_AXIS_MOTION, SDL_EVENT_GAMEPAD_BUTTON_DOWN, SDL_EVENT_GAMEPAD_BUTTON_UP: changed = true
            default: break
            }
        }
        if changed { update() }
    }
    private func refresh() {
        names = pads.map { SDL_GetGamepadName($0.pad).map { String(cString: $0) } ?? "Controller" }
        update()
    }

    func attach(_ h: EmulatorHost?) { host = h; update() }

    func key(_ code: UInt16, down: Bool) -> Bool {
        guard AppSettings.shared.keyMap[code] != nil else { return false }
        if down { keys.insert(code) } else { keys.remove(code) }
        update()
        return true
    }
    func releaseKeys() { keys.removeAll(); mouseButtons = []; update() }

    // The mouse, for whichever port has one.
    var hasMouse: Bool { AppSettings.shared.ports.contains(.mouse) }
    func mouse(_ b: PadButtons, down: Bool) {
        if down { mouseButtons.insert(b) } else { mouseButtons.remove(b) }
        update()
    }
    func mouseMoved(dx: Double, dy: Double) {
        guard let port = AppSettings.shared.ports.firstIndex(of: .mouse) else { return }
        let s = AppSettings.shared.mouseSpeed
        host?.moveMouse(port, dx: dx * s, dy: dy * s)
    }

    func update() {
        let s = AppSettings.shared
        // The first controller's for the first port with a pad in, along with the keyboard.
        var n = 0
        for port in s.ports.indices {
            var p = PadState(kind: s.ports[port])
            switch p.kind {
            case .none: break
            case .mouse:
                p.buttons = mouseButtons
                // (Its other two are the keyboard's Run and Select.)
                if keys.contains(where: { s.keyMap[$0] == .run }) { p.buttons.insert(.mouseRun) }
                if keys.contains(where: { s.keyMap[$0] == .select }) { p.buttons.insert(.mouseSelect) }
            case .pad, .pad6:
                if n == 0 { for k in keys { if let a = s.keyMap[k] { p.buttons.insert(a.button) } } }
                if pads.indices.contains(n) { p.buttons.formUnion(read(pads[n].pad)) }
                n += 1
            }
            host?.setInput(port, p)
        }
    }

    private func axis(_ p: OpaquePointer, _ a: SDL_GamepadAxis) -> Double {
        let v = Double(SDL_GetGamepadAxis(p, a)) / 32767
        return abs(v) < 0.12 ? 0 : max(-1, v)
    }
    private func read(_ p: OpaquePointer) -> PadButtons {
        // By where they are, and not what they're called. I's the one on the right, as it is on the console's, and the others are round about.
        let buttons: [(SDL_GamepadButton, PadButtons)] = [
            (SDL_GAMEPAD_BUTTON_EAST, .i), (SDL_GAMEPAD_BUTTON_SOUTH, .ii), (SDL_GAMEPAD_BUTTON_WEST, .iii), (SDL_GAMEPAD_BUTTON_NORTH, .iv),
            (SDL_GAMEPAD_BUTTON_LEFT_SHOULDER, .v), (SDL_GAMEPAD_BUTTON_RIGHT_SHOULDER, .vi), (SDL_GAMEPAD_BUTTON_START, .run), (SDL_GAMEPAD_BUTTON_BACK, .select),
            (SDL_GAMEPAD_BUTTON_DPAD_UP, .up), (SDL_GAMEPAD_BUTTON_DPAD_DOWN, .down), (SDL_GAMEPAD_BUTTON_DPAD_LEFT, .left), (SDL_GAMEPAD_BUTTON_DPAD_RIGHT, .right),
        ]
        var held: PadButtons = []
        for (b, x) in buttons where SDL_GetGamepadButton(p, b) { held.insert(x) }
        // The triggers are I and II again, for games that want them held.
        if axis(p, SDL_GAMEPAD_AXIS_LEFT_TRIGGER) > 0.3 { held.insert(.ii) }
        if axis(p, SDL_GAMEPAD_AXIS_RIGHT_TRIGGER) > 0.3 { held.insert(.i) }
        let x = axis(p, SDL_GAMEPAD_AXIS_LEFTX), y = axis(p, SDL_GAMEPAD_AXIS_LEFTY)
        if x < -0.5 { held.insert(.left) }
        if x > 0.5 { held.insert(.right) }
        if y < -0.5 { held.insert(.up) }
        if y > 0.5 { held.insert(.down) }
        return held
    }
}
