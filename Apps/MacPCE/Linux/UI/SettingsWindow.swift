import PceKit
import CGtk
import Foundation

@MainActor
enum SettingsWindow {
    private static var s: AppSettings { .shared }
    private static var m: Machine { .shared }
    private(set) static var open: Dialog?

    static func show(_ page: String? = nil) {
        if open != nil { return }
        let pages = ViewStack().add(general(), name: "general", title: "General", icon: "preferences-system-symbolic").add(picture(), name: "picture", title: "Picture & Sound", icon: "video-display-symbolic").add(controllers(), name: "controllers", title: "Controllers", icon: "input-gaming-symbolic")
            .add(systemCards(), name: "disc", title: "CD-ROM²", icon: "media-optical-symbolic")
        if let page { pages.visible = page }
        let d = Dialog(title: "Preferences", content: ToolbarView(content: pages).top(HeaderBar(title: pages.switcher(narrow: true))), width: 740, height: 620)
        open = d
        d.onClosed { open = nil }
        d.present(over: Ask.parent)
    }

    /// A switch for a setting, that follows it wherever it's changed.
    static func toggle(_ title: String, _ about: String? = nil, _ path: ReferenceWritableKeyPath<AppSettings, Bool>, _ then: @escaping () -> Void = {}) -> SwitchRow {
        let r = SwitchRow(title, subtitle: about, isOn: s[keyPath: path]) { if s[keyPath: path] != $0 { s[keyPath: path] = $0; then() } }
        r.track { r.isOn = s[keyPath: path] }
        return r
    }
    static func pick<T: Equatable>(_ title: String, _ about: String? = nil, _ all: [(T, String)], _ path: ReferenceWritableKeyPath<AppSettings, T>, _ then: @escaping () -> Void = {}) -> ComboRow {
        let r = ComboRow(title, subtitle: about, items: all.map(\.1), selected: all.firstIndex { $0.0 == s[keyPath: path] } ?? 0) { if s[keyPath: path] != all[$0].0 { s[keyPath: path] = all[$0].0; then() } }
        linux_preferences_combo_row_full_labels(cast(r.widget))
        r.track { r.selected = all.firstIndex { $0.0 == s[keyPath: path] } ?? 0 }
        return r
    }
    private static func general() -> Widget {
        let all = LaunchScreen.allCases
        return PreferencesPage {
            PreferencesGroup {
                ComboRow("When \(App.name) opens, show", items: all.map(\.title), selected: all.firstIndex(of: LaunchScreen.preference) ?? 0) { AppSettings.store.set(all[$0].rawValue, forKey: LaunchScreen.key) }
                Updates.row()
            }
            PreferencesGroup(title: "Console", description: "A SuperGrafx plays everything, but only five games used all of it. American games only play in an American one. Changing any of these starts the game again.") {
                pick("Console", nil, [("auto", "Whichever the game is for"), ("pcengine", "PC Engine"), ("supergrafx", "SuperGrafx")], \.console) { m.setupChanged() }
                pick("Sold in", nil, [("auto", "Whichever suits"), ("america", "America (TurboGrafx-16)"), ("japan", "Japan (PC Engine)")], \.region) { m.setupChanged() }
            }
            PreferencesGroup(title: "Running") {
                toggle("Rewind", "Keeps the last minute, to go back to and for the debugger’s backwards steps.", \.rewindEnabled) { m.optionsChanged() }
                toggle("Pause when \(App.name)’s in the background", nil, \.pauseInBackground)
            }
            PreferencesGroup(title: "AI Agents") {
                toggle("Let agents attach", "Programs on this computer, run by you, can work the console with MCP. Changes when \(App.name) next opens.", \.servesAgents)
            }
        }
    }

    private static func picture() -> Widget {
        let volume = Scale(value: s.volume, range: 0...1, step: 0.05) { s.volume = $0; m.applyVolume() }.drawValue(false).size(width: 240).accessibleLabel("Volume")
        return PreferencesPage {
            PreferencesGroup(title: "Picture") {
                pick("Style", nil, DisplayStyle.allCases.map { ($0, $0.name) }, \.displayStyle)
                toggle("Square pixels", "Otherwise they’re a little wide, as they were on a television.", \.squarePixels)
            }
            PreferencesGroup(title: "Sound") {
                ActionRow("Volume").suffix(volume)
                toggle("Mute", nil, \.muted) { m.applyVolume() }
            }
        }
    }

    private static func controllers() -> Widget {
        let connected = ActionRow("Connected"), kinds: [PortDevice] = [.pad, .pad6, .mouse, .none]
        connected.track { let n = InputCenter.shared.names; connected.subtitle = n.isEmpty ? "None: the keyboard is player 1" : n.joined(separator: ", ") }
        let ports = s.ports.indices.map { i in
            let r = ComboRow("Player \(i + 1)", items: kinds.map(\.name), selected: kinds.firstIndex(of: s.ports[i]) ?? 0) { if s.ports[i] != kinds[$0] { s.ports[i] = kinds[$0]; InputCenter.shared.update() } }
            r.track { r.selected = kinds.firstIndex(of: s.ports[i]) ?? 0 }
            return r
        }
        let speed = ActionRow("Mouse speed", subtitle: "Click the picture to use your mouse in the game; Esc gets it back. The keys for Run and Select are the mouse’s.")
            .suffix(Scale(value: s.mouseSpeed, range: 0.25...3, step: 0.05) { s.mouseSpeed = $0 }.drawValue(false).size(width: 180).accessibleLabel("Mouse speed"))
        speed.track { speed.isVisible = s.ports.contains(.mouse) }
        return PreferencesPage {
            PreferencesGroup(title: "Controllers", description: "Six buttons are for the few games that ask for them: they confuse the others. With more than one player there’s a multitap, as there had to be. Any controller that works with your computer works here: the first is player 1, the second player 2, and so on.") { ports; speed; connected }
            PreferencesGroup(title: "Keyboard", description: "Click a key to change it. Backspace clears it, and Esc leaves it as it was.") { KeyRows.make(KeyAction.allCases) }.headerSuffix(Button("Restore Defaults") { s.keyMap = KeyAction.standard }.style("flat"))
        }
    }

    /// Which System Card discs are started with.
    private static func systemCards() -> Widget {
        let list = ListBox().style("boxed-list")
        func add(_ u: URL) { do { try s.addSystemCard(u); m.systemCardChanged() } catch { Ask.tell("System Card", error.localizedDescription) } }
        list.track {
            let chosen = s.systemURL == nil ? "" : s.systemCard
            let ours = CheckButton("", isOn: chosen.isEmpty)
            @MainActor func row(_ name: String, _ about: String, _ file: String, _ b: CheckButton) -> Widget {
                b.object.on("toggled") { if b.isOn, s.systemCard != file { MainLoop.after(0) { s.systemCard = file; m.systemCardChanged() } } }
                let r = ActionRow(name, subtitle: about).prefix(b.align(vertical: GTK_ALIGN_CENTER).accessibleLabel(name))
                adw_action_row_set_activatable_widget(cast(r.widget), b.widget)
                return r
            }
            list.set([row("\(App.name) System Card", "Free, and part of \(App.name)", "", ours)] + s.systemCards.map { c in row(c.name, c.file, c.file, CheckButton("", isOn: chosen == c.file).group(with: ours)) })
        }
        let page = PreferencesPage {
            PreferencesGroup(title: "System Card", description: "A disc needs a System Card in the console to start it. The free one runs a lot of homebrew, but most games that were sold need a real one, for its music, drawing or lettering, and \(App.name) can’t include that: if you have one, you can copy it to a file and add it here. Super System Card 3.0 plays nearly everything. Changing it starts the disc again.") {
                list
                Button("Add a System Card…") { Platform.choose([], "Choose a System Card: a 256K file, or 512K", add) }.align(horizontal: GTK_ALIGN_START).margin(top: 12)
            }
            PreferencesGroup { toggle("Arcade Card", "Two more megabytes, for the dozen or so games that wanted them.", \.arcadeCard) { m.systemCardChanged() } }
        }
        page.onDropFiles { u, _, _ in if let f = u.first { add(f) }; return true }
        return page
    }
}

/// Which keys do what, to change.
@MainActor
enum KeyRows {
    private static var s: AppSettings { .shared }
    static func make(_ all: [KeyAction]) -> [Widget] { all.map(row) }
    private static func row(_ a: KeyAction) -> Widget {
        let b = Button().align(vertical: GTK_ALIGN_CENTER).size(width: 130)
        var waiting = false
        func label() {
            let k = s.keyMap.filter { $0.value == a }.keys.sorted().map(KeyAction.keyName)
            b.label = waiting ? "Press a key…" : k.isEmpty ? "—" : k.joined(separator: ", ")
        }
        b.track { label() }
        b.onClicked { waiting = true; b.grabFocus(); label() }
        let keys = KeyController()
        keys.phase(GTK_PHASE_CAPTURE)
        keys.onPressed { _, code, _ in
            guard waiting, let k = PCKeys.macCode(code) else { return false }
            waiting = false
            var m = s.keyMap.filter { $0.value != a }
            if k != 51 { m[k] = a }
            if k != 53 { s.keyMap = m }
            label()
            return true
        }
        b.add(keys)
        let focus = FocusController()
        focus.onLeave { waiting = false; label() }
        b.add(focus)
        return ActionRow(a.name).suffix(b)
    }
}
