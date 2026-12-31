import PceKit
import CGtk
import Foundation

/// What's in the console: what sort of thing it is, what's on it, and what's been saved.
@MainActor
enum CartridgeWindow {
    private static var m: Machine { .shared }

    static func make() -> Window {
        let bin = Bin()
        let bar = HeaderBar().end(Button(icon: "folder-symbolic") { Platform.open(Machine.savesFolder) }.tooltip("Show every game’s saves"))
        let w = toolWindow("Game", 560, 620, header: bar, bin.expand())
        w.track {
            w.title = m.isOn ? m.title : "Game"
            bin.child = m.cartridge.map(page) ?? StatusPage(icon: "applications-games-symbolic", title: "Nothing in it", description: "Put a HuCard or a disc in, and this is where to see what’s inside it.")
        }
        return w
    }

    private static func fact(_ n: String, _ v: String) -> ActionRow { ActionRow(n, subtitle: v).property().subtitleSelectable() }

    private static func page(_ c: Machine.Cartridge) -> Widget {
        let j = c.json, tracks = j["tracks"] as? [JSON] ?? [], system = j["system"] as? JSON, yes = { (v: Any?) in v as? Bool ?? false }
        return PreferencesPage {
            PreferencesGroup(title: c.isDisc ? "Disc" : "HuCard") {
                fact("Kind", words(j["layout"]))
                if !c.isDisc {
                    fact("Made for", yes(j["supergrafx"]) ? "SuperGrafx" : yes(j["american"]) ? "TurboGrafx-16" : "PC Engine")
                    fact("ROM", size(j["romSize"] as? Int ?? 0))
                } else {
                    fact("Tracks", "\(tracks.count), \(tracks.filter { $0["kind"] as? String == "audio" }.count) of them music")
                    if !yes(j["boots"]) { ActionRow("It doesn’t start by itself: it may be only music, or for something else").prefix(Icon("dialog-warning-symbolic").style("warning")) }
                }
                fact("CRC", words(j["crc"]).uppercased())
                fact("File", c.url.lastPathComponent).suffix(Button(icon: "folder-open-symbolic") { Platform.reveal(c.url) }.style("flat").align(vertical: GTK_ALIGN_CENTER).tooltip("Show in Files"))
            }
            if let system {
                PreferencesGroup(title: "System Card", description: yes(system["ours"]) ? "This is the free one. If the disc doesn’t start, or it’s missing its music, it may need a real one: see Preferences ▸ CD-ROM²." : nil) {
                    fact("Started by", words(system["name"]))
                    fact("Its memory", yes(system["super"]) ? "256K" : "64K")
                }
            }
            if !tracks.isEmpty {
                PreferencesGroup(title: "Tracks") {
                    tracks.map { t in ActionRow("\(t["number"] as? Int ?? 0)").prefix(Icon(t["kind"] as? String == "audio" ? "audio-x-generic-symbolic" : "text-x-generic-symbolic")).suffix(Label(words(t["length"]), style: "numeric")) }
                }
            }
            PreferencesGroup(title: "Saved Games", description: "The 2K of backup memory in the CD unit, which not every HuCard uses. Each game here has its own, so it never fills up. It’s written as the game does it, and put back when it’s next played. The files are .srm: a plain copy of the memory.") {
                fact("Kept in", m.ramURL(c.url).lastPathComponent)
                ButtonRow("Save a Copy…") { m.exportRAM() }
                ButtonRow("Load…") { m.importRAM() }
                ButtonRow("Clear…") {
                    Ask.confirm("Clear what this game has saved?", "Everything it’s saved is lost, and it’s switched off and on. This can’t be undone.", "_Clear") { m.clearRAM() }
                }.style("destructive-action")
            }
        }
    }
    private static func words(_ v: Any?) -> String { (v as? String ?? "").trimmingCharacters(in: .whitespaces) }
    private static func size(_ n: Int) -> String { n >= 1 << 20 ? "\((Double(n) / Double(1 << 20)).formatted(.number.precision(.fractionLength(0...1)))) MB" : n >= 1024 ? "\(n / 1024) KB" : "\(n) bytes" }
}
