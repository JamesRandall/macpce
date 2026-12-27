import GameController
import PceKit
import SwiftUI
import UniformTypeIdentifiers

struct SettingsView: View {
    var body: some View {
        TabView {
            Tab("General", systemImage: "gearshape") { GeneralSettings() }
            Tab("Picture & Sound", systemImage: "tv") { PictureSettings() }
            Tab("Controllers", systemImage: "gamecontroller") { ControllerSettings() }
            Tab("CD-ROM²", systemImage: "opticaldisc") { SystemCardView() }
        }
        .frame(width: 580)
    }
}

private struct GeneralSettings: View {
    @State private var s = AppSettings.shared
    @AppStorage(LaunchScreen.key, store: AppSettings.store) private var launch = LaunchScreen.preference
    var body: some View {
        Form {
            Picker("When MacPCE opens, show", selection: $launch) { ForEach(LaunchScreen.allCases) { Text($0.title).tag($0) } }
            Section("Console") {
                Picker(selection: $s.console) { Text("Whichever the game is for").tag("auto"); Text("PC Engine").tag("pcengine"); Text("SuperGrafx").tag("supergrafx") } label: { Text("Console"); Text("A SuperGrafx plays everything, but only five games used all of it.") }
                    .onChange(of: s.console) { Machine.shared.setupChanged() }
                Picker(selection: $s.region) { Text("Whichever suits").tag("auto"); Text("America (TurboGrafx-16)").tag("america"); Text("Japan (PC Engine)").tag("japan") } label: { Text("Sold in"); Text("American games only play in an American one. Changing any of these starts the game again.") }
                    .onChange(of: s.region) { Machine.shared.setupChanged() }
            }
            Section("Running") {
                Toggle(isOn: $s.rewindEnabled) { Text("Rewind"); Text("Keeps the last minute, to go back to and for the debugger’s backwards steps.") }.onChange(of: s.rewindEnabled) { Machine.shared.optionsChanged() }
                Toggle("Pause when MacPCE’s in the background", isOn: $s.pauseInBackground)
            }
            Section("AI Agents") {
                Toggle(isOn: $s.servesAgents) { Text("Let agents attach"); Text("Programs on this Mac, run by you, can work the console with MCP. Changes when MacPCE next opens.") }
            }
        }.formStyle(.grouped).fixedSize(horizontal: false, vertical: true)
    }
}

struct PictureSettings: View {
    @State private var s = AppSettings.shared
    var body: some View {
        Form {
            Section("Picture") {
                Picker("Style", selection: $s.displayStyle) { ForEach(DisplayStyle.allCases) { Text($0.name).tag($0) } }.pickerStyle(.segmented)
                Toggle(isOn: $s.squarePixels) { Text("Square pixels"); Text("Otherwise they’re a little wide, as they were on a television.") }
            }
            Section("Sound") {
                Slider(value: $s.volume, in: 0...1) { Text("Volume") } minimumValueLabel: { Image(systemName: "speaker") } maximumValueLabel: { Image(systemName: "speaker.wave.3") }
                    .onChange(of: s.volume) { Machine.shared.applyVolume() }
                Toggle("Mute", isOn: $s.muted).onChange(of: s.muted) { Machine.shared.applyVolume() }
            }
        }.formStyle(.grouped).fixedSize(horizontal: false, vertical: true)
    }
}

struct ControllerSettings: View {
    @State private var s = AppSettings.shared
    @State private var waiting: KeyAction?
    @State private var monitor: Any?
    @State private var connected: [String] = []
    private let columns = [GridItem(.flexible(), spacing: 20), GridItem(.flexible())]

    var body: some View {
        Form {
            Section {
                ForEach(s.ports.indices, id: \.self) { i in
                    Picker("Player \(i + 1)", selection: $s.ports[i]) { ForEach([PortDevice.pad, .pad6, .mouse, .none]) { Text($0.name).tag($0) } }
                        .onChange(of: s.ports[i]) { InputCenter.shared.update() }
                }
                if s.ports.contains(.mouse) { Slider(value: $s.mouseSpeed, in: 0.25...3) { Text("Mouse speed"); Text("Click the picture to use your mouse in the game; Esc gets it back. The keys for Run and Select are the mouse’s.") } }
                LabeledContent("Connected", value: connected.isEmpty ? "None: the keyboard is player 1" : connected.joined(separator: ", "))
            } header: { Text("Controllers") } footer: { Text("Six buttons are for the few games that ask for them: they confuse the others. With more than one player there’s a multitap, as there had to be. Any controller that works with your Mac works here: the first is player 1, the second player 2, and so on.").foregroundStyle(.secondary) }
            Section {
                LazyVGrid(columns: columns, spacing: 6) {
                    ForEach(KeyAction.allCases) { a in
                        HStack {
                            Text(a.name)
                            Spacer()
                            Button(waiting == a ? "Press a key…" : keys(a)) { wait(a) }.frame(minWidth: 90).foregroundStyle(waiting == a ? Color.accentColor : .primary)
                        }.font(.callout)
                    }
                }
            } header: { HStack { Text("Keyboard"); Spacer(); Button("Restore Defaults") { s.keyMap = KeyAction.standard } } } footer: { Text("Delete clears a key.").foregroundStyle(.secondary) }
        }
        .formStyle(.grouped).frame(height: 640)
        .onAppear { list() }
        .onReceive(NotificationCenter.default.publisher(for: .GCControllerDidConnect)) { _ in list() }
        .onReceive(NotificationCenter.default.publisher(for: .GCControllerDidDisconnect)) { _ in list() }
        .onDisappear { stop() }
    }
    private func list() { connected = GCController.controllers().map { $0.vendorName ?? "Controller" } }
    private func keys(_ a: KeyAction) -> String {
        let k = s.keyMap.filter { $0.value == a }.keys.sorted().map(KeyAction.keyName)
        return k.isEmpty ? "—" : k.joined(separator: ", ")
    }
    private func wait(_ a: KeyAction) {
        stop()
        waiting = a
        monitor = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .flagsChanged]) { e in
            if e.type == .flagsChanged, e.modifierFlags.isDisjoint(with: [.shift, .control, .option]) { return e }
            var m = s.keyMap.filter { $0.value != a }
            if e.keyCode != 51 { m[e.keyCode] = a }
            if e.keyCode != 53 { s.keyMap = m }
            stop()
            return nil
        }
    }
    private func stop() { if let monitor { NSEvent.removeMonitor(monitor) }; monitor = nil; waiting = nil }
}

/// Which System Card discs are started with.
struct SystemCardView: View {
    @State private var s = AppSettings.shared
    @State private var list: [AppSettings.SystemCard] = []
    @State private var error: String?
    var body: some View {
        Form {
            Section {
                Picker("System Card", selection: Binding(get: { s.systemURL == nil ? "" : s.systemCard }, set: { s.systemCard = $0; Machine.shared.systemCardChanged() })) {
                    VStack(alignment: .leading) { Text("MacPCE System Card"); Text("Free, and part of MacPCE").font(.caption).foregroundStyle(.secondary) }.tag("")
                    ForEach(list) { b in VStack(alignment: .leading) { Text(b.name); Text(b.file).font(.caption).foregroundStyle(.secondary) }.tag(b.file) }
                }.pickerStyle(.radioGroup).labelsHidden()
                Button("Add a System Card…") { choose() }
                if let error { Text(error).foregroundStyle(.red) }
            } header: { Text("System Card") } footer: {
                Text("A disc needs a System Card in the console to start it. The free one runs a lot of homebrew, but most games that were sold need a real one, for its music, drawing or lettering, and MacPCE can’t include that: if you have one, you can copy it to a file and add it here. Super System Card 3.0 plays nearly everything. Changing it starts the disc again.").foregroundStyle(.secondary)
            }
            Section {
                Toggle(isOn: $s.arcadeCard) { Text("Arcade Card"); Text("Two more megabytes, for the dozen or so games that wanted them.") }.onChange(of: s.arcadeCard) { Machine.shared.systemCardChanged() }
            }
        }
        .formStyle(.grouped).fixedSize(horizontal: false, vertical: true)
        .onAppear { list = s.systemCards }
        .dropDestination(for: URL.self) { u, _ in u.first.map(add); return true }
    }
    private func choose() {
        let p = NSOpenPanel()
        p.message = "Choose a System Card: a 256K file, or 512K"
        if p.runModal() == .OK, let u = p.url { add(u) }
    }
    private func add(_ u: URL) {
        do { try s.addSystemCard(u); list = s.systemCards; error = nil; Machine.shared.systemCardChanged() } catch { self.error = error.localizedDescription }
    }
}
