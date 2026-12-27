import PceKit
import SwiftUI

/// What's in the console: what sort of thing it is, what's on it, and what's been saved.
struct CartridgeWindow: View {
    @State private var machine = Machine.shared
    @State private var clearing = false

    var body: some View {
        Group {
            if let c = machine.cartridge {
                let j = c.json, tracks = j["tracks"] as? [JSON] ?? [], system = j["system"] as? JSON
                Form {
                    Section(c.isDisc ? "Disc" : "HuCard") {
                        LabeledContent("Kind", value: words(j["layout"]))
                        if !c.isDisc {
                            LabeledContent("Made for", value: yes(j["supergrafx"]) ? "SuperGrafx" : yes(j["american"]) ? "TurboGrafx-16" : "PC Engine")
                            LabeledContent("ROM", value: size(j["romSize"] as? Int ?? 0))
                        } else {
                            LabeledContent("Tracks", value: "\(tracks.count), \(tracks.filter { $0["kind"] as? String == "audio" }.count) of them music")
                            if !yes(j["boots"]) { Label("It doesn’t start by itself: it may be only music, or for something else", systemImage: "exclamationmark.triangle").foregroundStyle(.orange) }
                        }
                        LabeledContent("CRC", value: words(j["crc"]).uppercased())
                        LabeledContent("File") { Button(c.url.lastPathComponent) { NSWorkspace.shared.activateFileViewerSelecting([c.url]) }.buttonStyle(.link).help("Show in Finder") }
                    }
                    if let system {
                        Section {
                            LabeledContent("Started by", value: words(system["name"]))
                            LabeledContent("Its memory", value: yes(system["super"]) ? "256K" : "64K")
                        } header: { Text("System Card") } footer: {
                            if yes(system["ours"]) { Text("This is the free one. If the disc doesn’t start, or it’s missing its music, it may need a real one: see Settings ▸ CD-ROM².").foregroundStyle(.secondary) }
                        }
                    }
                    if !tracks.isEmpty {
                        Section("Tracks") {
                            ForEach(tracks.indices, id: \.self) { i in
                                let t = tracks[i]
                                LabeledContent { Text(words(t["length"])).monospacedDigit() } label: { Label("\(t["number"] as? Int ?? 0)", systemImage: t["kind"] as? String == "audio" ? "music.note" : "doc") }
                            }
                        }
                    }
                    Section {
                        LabeledContent("Kept in", value: machine.ramURL(c.url).lastPathComponent)
                        HStack {
                            Button("Save a Copy…") { machine.exportRAM() }
                            Button("Load…") { machine.importRAM() }
                            Spacer()
                            Button("Clear…", role: .destructive) { clearing = true }
                        }
                    } header: { Text("Saved Games") } footer: {
                        Text("The 2K of backup memory in the CD unit, which not every HuCard uses. Each game here has its own, so it never fills up. It’s written as the game does it, and put back when it’s next played. The files are .srm: a plain copy of the memory.").foregroundStyle(.secondary)
                    }
                }.formStyle(.grouped)
            } else {
                ContentUnavailableView("Nothing in it", systemImage: "gamecontroller", description: Text("Put a HuCard or a disc in, and this is where to see what’s inside it."))
            }
        }
        .frame(minWidth: 460, minHeight: 420)
        .navigationTitle(machine.isOn ? machine.title : "Game")
        .toolbar { Button { NSWorkspace.shared.open(Machine.savesFolder) } label: { Label("Saves Folder", systemImage: "folder") }.help("Show every game’s saves in the Finder") }
        .confirmationDialog("Clear what this game has saved?", isPresented: $clearing) { Button("Clear", role: .destructive) { machine.clearRAM() } } message: { Text("Everything it’s saved is lost, and it’s switched off and on. This can’t be undone.") }
    }
    private func words(_ v: Any?) -> String { (v as? String ?? "").trimmingCharacters(in: .whitespaces) }
    private func yes(_ v: Any?) -> Bool { v as? Bool ?? false }
    private func size(_ n: Int) -> String { Int64(n).formatted(.byteCount(style: .memory)) }
}
