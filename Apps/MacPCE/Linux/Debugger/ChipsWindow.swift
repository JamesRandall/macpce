import PceKit
import CGtk
import Foundation

/// Everything inside: the picture and what changes on its way down, the
/// sound, and the CD unit.
@MainActor
enum ChipsWindow {
    enum Tab: String, CaseIterable { case raster = "Raster", sound = "Sound", disc = "CD-ROM²", everything = "The Rest" }
    private static var m: Machine { .shared }
    private static var d: DebuggerModel { m.debugger }

    static func make() -> Window { make(.raster) }
    static func make(_ tab: Tab) -> Window {
        let tabs = Tabs([(Tab.raster.rawValue, RasterView().widget), (Tab.sound.rawValue, sound()), (Tab.disc.rawValue, disc()), (Tab.everything.rawValue, everything())], selected: Tab.allCases.firstIndex(of: tab)!)
        let title = WindowTitle("Hardware")
        let w = toolWindow("Hardware", 1040, 700, header: HeaderBar(title: title).start(tabs.group), tabs.stack)
        w.minimumSize(width: 820, height: 480)
        w.track { title.subtitle = m.isOn ? m.paused ? "Paused" : "Running" : "The console’s off"; tabs.stack.isEnabled = m.isOn }
        d.watchers += 1
        d.wantsHardware += 1
        d.refresh()
        w.onDestroy { d.watchers -= 1; d.wantsHardware -= 1 }
        return w
    }

    /// The hardware, whenever there's more of it.
    private static func follow(_ w: Widget, _ show: @escaping @MainActor (JSON) -> Void) { w.track { _ = d.hardwareNumber; show(d.hardware) } }
    private static func page(_ w: Widget) -> Widget { ScrolledWindow(w.margin(20)) }

    /// The debugger's, at its side.
    static func little() -> Widget {
        let b = FactsView()
        let box = Box(.vertical, spacing: 16) {
            Button("All the Hardware…").action("app.hardware").align(horizontal: GTK_ALIGN_START)
            pictures()
            Box(.vertical, spacing: 5) { Label("Sound", style: "heading").xalign(0); voices(compact: true) }
            b.box
        }
        follow(box) { b.show(interrupts($0)) }
        box.onMap { d.wantsHardware += 1; d.refresh() }
        box.onUnmap { d.wantsHardware -= 1 }
        return ScrolledWindow(box.margin(14), horizontal: GTK_POLICY_NEVER)
    }
    private static func everything() -> Widget {
        let side = FactsView(), b = Box(.horizontal, spacing: 40) { pictures().align(vertical: GTK_ALIGN_START); side.box.align(vertical: GTK_ALIGN_START) }.homogeneous()
        follow(b) { side.show(registers($0) + interrupts($0)) }
        return page(b)
    }

    // MARK: Facts

    static func part(_ h: JSON, _ k: String) -> JSON { h[k] as? JSON ?? [:] }
    static func names(_ v: Any?) -> String { let l = v as? [String] ?? []; return l.isEmpty ? "none" : l.joined(separator: ", ") }
    static func yes(_ v: Any?) -> Bool { v as? Bool ?? false }

    /// The picture, with its two odd colours, and the chips it's made by.
    private static func pictures() -> Widget {
        let p = FactsView(), chips = FactsView()
        var colours = [0, 0], areas: [DrawingArea] = []
        let rows = ["Backdrop", "Border"].enumerated().map { i, n -> Widget in
            let d = DrawingArea(width: 26, height: 13) { c, w, h in c.paint(Paint(colours[i])); c.roundedRectangle(0, 0, w, h, radius: 3); c.fill() }.align(vertical: GTK_ALIGN_CENTER)
            areas.append(d)
            return Box(.horizontal, spacing: 12) { Label(n, style: "dim-label").xalign(0).expand(horizontal: true); d }
        }
        let b = Box(.vertical, spacing: 16) { Box(.vertical, spacing: 5) { p.box; rows }; chips.box }
        follow(b) { h in
            p.show([picture(h)])
            chips.show((h["chips"] as? [JSON] ?? []).map(chip))
            let new = ["backdrop", "border"].map { k in let c = Int(u32(part(h, "picture")[k])); return (c & 0xFF) << 16 | c & 0xFF00 | c >> 16 & 0xFF }
            if new != colours { colours = new; areas.forEach { $0.queueDraw() } }
        }
        return b
    }
    private static func picture(_ h: JSON) -> Facts {
        // (Which chip's in front, in a SuperGrafx.)
        let p = part(h, "picture"), both = (h["priority"] as? JSON).map { v in
            [("Windows", (v["windows"] as? [Int] ?? []).map(String.init).joined(separator: ", ")), ("Priority", (v["priority"] as? [Int] ?? []).map { String(format: "$%02X", $0) }.joined(separator: " ")),
             ("ST0 to ST2 go to", yes(v["stSecond"]) ? "the second chip" : "the first chip")]
        } ?? []
        return Facts("The Picture", [("Size", "\(p["width"] ?? 0) × \(p["height"] ?? 0)"), ("Line, dot", "\(p["line"] ?? 0) of \(p["lines"] ?? 0), \(p["dot"] ?? 0)"), ("Frame", "\(p["frame"] ?? 0)"),
                                     ("Dots", "\((p["dotClock"] as? Double ?? 0).formatted()) MHz"), ("Colours", yes(p["grey"]) ? "greys" : "512")] + both)
    }
    private static func chip(_ c: JSON) -> Facts {
        let d = part(c, "display"), i = part(c, "interrupts"), s = part(c, "status"), m = part(c, "dma")
        let n = { (l: Any?) in (l as? [Int] ?? [0, 0]).map(String.init) }
        let showing = [yes(c["background"]) ? "background" : nil, yes(c["sprites"]) ? "sprites" : nil].compactMap { $0 }.joined(separator: " and ")
        return Facts(c["name"] as? String == "VDC" ? "HuC6270" : "The Second HuC6270", [
            ("Showing", showing.isEmpty ? "nothing" : showing), ("Display", n(d["size"]).joined(separator: " × ")), ("Map", n(c["map"]).joined(separator: " × ") + " tiles"), ("Scrolled", n(c["scroll"]).joined(separator: ", ")),
            ("Raster line", "\(c["raster"] ?? 0)\(yes(i["raster"]) ? ", stops at \(i["rasterLine"] ?? 0)" : "")"),
            ("Interrupts", names([("vblank", "vblank"), ("raster", "raster"), ("collision", "collision"), ("overflow", "overflow"), ("spritesCopied", "sprites copied"), ("copied", "copied")].filter { yes(i[$0.0]) }.map(\.1))),
            ("It’s seen", names([("vblank", "vblank"), ("raster", "raster"), ("collision", "collision"), ("overflow", "too many sprites"), ("spritesCopied", "sprites copied"), ("copied", "copied")].filter { yes(s[$0.0]) }.map(\.1))),
            ("Sprites from", String(format: "$%04X, ", c["spriteTable"] as? Int ?? 0) + (m["sprites"] as? String ?? "")),
            ("Copying", yes(m["copying"]) ? String(format: "$%04X to $%04X, %d words", m["from"] as? Int ?? 0, m["to"] as? Int ?? 0, m["length"] as? Int ?? 0) : "nothing")])
    }
    /// Every register, as it was last written.
    static func registers(_ h: JSON) -> [Facts?] {
        (h["chips"] as? [JSON] ?? []).map { c in Facts("\(c["name"] as? String ?? "") Registers", (c["registers"] as? [JSON] ?? []).map { ($0["name"] as? String ?? "", String(format: "$%04X", $0["value"] as? Int ?? 0)) }) }
    }
    static func interrupts(_ h: JSON) -> [Facts?] {
        let t = part(h, "timer")
        return [Facts("Interrupts", (part(h, "interrupts")["list"] as? [JSON] ?? []).map { i in
                    (["IRQ1": "Video, IRQ1", "IRQ2": "CD, IRQ2"][i["name"] as? String ?? ""] ?? "Timer", "\(yes(i["disabled"]) ? "off" : "on")\(yes(i["asking"]) ? ", waiting" : "")")
                } + [("The timer’s at", yes(t["on"]) ? "\(t["count"] ?? 0) of \(t["reload"] ?? 0), \((t["hz"] as? Double ?? 0).formatted(.number.precision(.fractionLength(0)))) Hz" : "off")]),
                Facts("Controllers", (h["pads"] as? [JSON] ?? []).enumerated().map { n, p in
                    n == 0 || yes(h["tap"]) ? ("Player \(n + 1), \(["pad": "two buttons", "pad6": "six buttons", "mouse": "a mouse"][p["kind"] as? String ?? ""] ?? "nothing")", names(p["buttons"])) : nil
                } + [("Multitap", yes(h["tap"]) ? "in" : "no")]),
                (h["cardBank"] as? Int).map { Facts("The HuCard", [("Its upper half shows", "part \($0 + 1) of 4")]) }]
    }

    // MARK: Switches

    /// The background and the sprites, to take away and put back.
    static func layers() -> Widget {
        let row = Box(.horizontal, spacing: 5)
        var shown = 0
        row.track {
            // (A SuperGrafx has two of each.)
            let all = m.console.hasPrefix("Super") ? ["Background", "Sprites", "Second", "Its Sprites"] : ["Background", "Sprites"]
            guard all.count != shown else { return }
            shown = all.count
            row.removeAll()
            for (i, n) in all.enumerated() {
                let l = Label(n, style: "caption-heading"), b = Button(child: l) { m.hide(layers: m.hiddenLayers ^ 1 << i) }.style("layer")
                b.track { let off = m.hiddenLayers >> i & 1 == 1; l.setStyle("off", off); b.tooltip(off ? "Draw \(n) again" : "Don’t draw \(n)") }
                row.append(b)
            }
        }
        return Box(.vertical, spacing: 5) { Label("Layers", style: "heading").xalign(0); row }
    }

    /// The six voices, and the CD unit's two, to look at and to silence.
    static func voices(compact: Bool) -> Widget {
        struct Voice { var name: String, kind: String, level: Double, muted: Bool }
        let short = ["1", "2", "3", "4", "5", "6", "AD", "CD"]
        let row = Box(.horizontal, spacing: compact ? 3 : 8).homogeneous()
        var bars: [(area: DrawingArea, label: Label, button: Button)] = [], all: [Voice] = [], names: [String] = []
        follow(row) { h in
            all = (part(h, "sound")["voices"] as? [JSON] ?? []).map { v in
                Voice(name: v["name"] as? String ?? "", kind: v["kind"] as? String ?? "", level: min(1, max(0, Double(v["level"] as? Int ?? 0) / 1023)), muted: yes(v["muted"]))
            }
            let new = all.map(\.name)
            if new != names {
                names = new
                row.removeAll()
                bars = new.enumerated().map { i, name in
                    let area = DrawingArea(width: compact ? 12 : 24, height: compact ? 40 : 120) { c, w, h in
                        guard all.indices.contains(i) else { return }
                        c.color(0.5, 0.5, 0.5, 0.2); c.roundedRectangle(0, 0, w, h, radius: 4); c.fill()
                        let v = all[i], up = h * v.level
                        if up > 0 { c.paint(v.muted ? Paint(0.5, 0.5, 0.5) : v.kind == "wave" ? Look.orange : v.kind == "noise" || v.kind == "direct" ? Look.amber : Look.red); c.roundedRectangle(0, h - up, w, up, radius: min(4, up / 2)); c.fill() }
                    }
                    let label = Label(compact ? short[min(i, 7)] : name, style: "caption-heading")
                    let b = Button(child: Box(.vertical, spacing: 3) { area; label }) { m.mute(voices: all.enumerated().reduce(0) { $0 | ($1.element.muted ? 1 << $1.offset : 0) } ^ 1 << i) }.style("flat").tooltip(name)
                    b.style("voice")
                    row.append(b)
                    return (area, label, b)
                }
            }
            for (i, b) in bars.enumerated() { b.area.queueDraw(); b.label.setStyle("off", all[i].muted); b.button.accessibleLabel(names[i] + (all[i].muted ? ", silenced" : "")) }
        }
        let about = compact ? "Click a voice to silence it." : "Six that play a wave of 32 steps, the last two of which can be noise instead; and the CD unit’s speech and music. Click one to silence it."
        return Box(.vertical, spacing: 6) { Label(about, style: "caption", "dim-label").xalign(0).wrap(); row }
    }

    // MARK: Sound, and the CD unit

    /// A wave's 32 steps, from 0 to 31.
    private static func draw(_ wave: [Int], on: Bool, _ c: Cairo, _ w: Double, _ h: Double, _ me: Widget) {
        guard !wave.isEmpty else { return }
        for (i, v) in wave.enumerated() {
            let y = h - 1 - (h - 2) * Double(v) / 31, x = w * Double(i) / Double(wave.count)
            if i == 0 { c.move(x, y) } else { c.line(x, y) }
            c.line(w * Double(i + 1) / Double(wave.count), y)
        }
        if on { c.paint(Look.orange) } else { c.foreground(of: me, alpha: 0.5) }
        c.stroke(width: 1.3)
    }

    private static func sound() -> Widget {
        struct Row { var words: [String], wave: [Int], on: Bool }
        let table = Grid(rowSpacing: 7, columnSpacing: 18), all = FactsView()
        var rows: [Row] = [], labels: [[Label]] = [], waves: [DrawingArea] = []
        let b = Box(.vertical, spacing: 18) {
            voices(compact: false)
            Box(.horizontal, spacing: 40) { table; all.box.size(width: 260).align(horizontal: GTK_ALIGN_START, vertical: GTK_ALIGN_START) }
        }
        follow(b) { h in
            let s = part(h, "sound"), lfo = part(s, "lfo"), balance = s["balance"] as? [Int] ?? [0, 0]
            rows = (s["voices"] as? [JSON] ?? []).map { v in
                let kind = v["kind"] as? String ?? "", on = v["phase"] as? String == "on", side = v["balance"] as? [Int] ?? v["volume"] as? [Int] ?? [0, 0], hz = v["hz"] as? Double ?? 0
                return Row(words: [v["name"] as? String ?? "", !on ? "off" : ["wave": yes(v["bent"]) ? "bent by 2" : "a wave", "noise": "noise", "direct": "samples", "adpcm": "speech", "disc": "playing"][kind] ?? kind,
                                   hz > 0 && on ? "\(Int(hz)) Hz" : "", (v["loudness"] as? Int).map(String.init) ?? "", "\(side[0]), \(side[1])"], wave: v["wave"] as? [Int] ?? [], on: on)
            }
            if labels.count != rows.count {
                (labels, waves) = ([], [])
                table.removeAll()
                for (x, n) in ["Voice", "Now", "Wave", "Pitch", "Loudness", "Left, right"].enumerated() { table.attach(Label(n, style: "dim-label").xalign(0), column: Int32(x), row: 0) }
                for i in rows.indices {
                    weak var me: DrawingArea?
                    let d = DrawingArea(width: 96, height: 26) { c, w, h in if let me, rows.indices.contains(i) { draw(rows[i].wave, on: rows[i].on, c, w, h, me) } }
                    me = d
                    // (As wide as they'll need, so that nothing moves about.)
                    let l = [8, 9, 8, 4, 8].map { Label("", style: "numeric").xalign(0).widthChars($0) }
                    for (x, w) in zip([0, 1, 3, 4, 5], l) { table.attach(w, column: Int32(x), row: Int32(i + 1)) }
                    table.attach(d, column: 2, row: Int32(i + 1))
                    labels.append(l)
                    waves.append(d)
                }
            }
            for (r, l) in zip(rows, labels) { for (t, w) in zip(r.words, l) where w.text != t { w.text = t } }
            waves.forEach { $0.queueDraw() }
            all.show([Facts("All Together", [("Left, right", "\(balance[0]), \(balance[1])"), ("Voice 2 bends voice 1", yes(lfo["on"]) ? "yes" : "no"), yes(lfo["on"]) ? ("Rate, depth", "\(lfo["rate"] ?? 0), \(lfo["depth"] ?? 0)") : nil])])
        }
        return page(b)
    }

    private static func disc() -> Widget {
        let facts = FactsView(), asked = WordTable(headed: false), nothing = Label("Nothing yet", style: "dim-label").xalign(0), both = Stack()
        let b = Box(.horizontal, spacing: 40) {
            facts.box.size(width: 300).align(horizontal: GTK_ALIGN_START, vertical: GTK_ALIGN_START)
            Box(.vertical, spacing: 5) { Label("What It’s Been Asked", style: "heading").xalign(0); nothing; asked.grid }.align(vertical: GTK_ALIGN_START)
        }
        both.add(StatusPage(icon: "media-optical-symbolic", title: "No disc", description: "Open a CD-ROM² disc, and this is where the drive, its music and its speech are."), name: "none").add(page(b), name: "disc")
        follow(both) { h in
            both.visible = h["cd"] is JSON ? "disc" : "none"
            guard let c = h["cd"] as? JSON else { return }
            let a = part(c, "audio"), s = part(c, "adpcm"), f = part(c, "fader"), l = c["history"] as? [JSON] ?? []
            facts.show([
                Facts("The Drive", [("Now", c["phase"] as? String ?? ""), ("At", c["place"] as? String ?? ""), ("Sectors to read", "\(c["left"] ?? 0)"), ("Read so far", "\(c["reads"] ?? 0)"), ("Backup memory", yes(c["locked"]) ? "locked" : "open")]),
                Facts("Music", [("Now", a["state"] as? String ?? ""), ("Track", "\(a["track"] ?? 0)"), ("At", a["place"] as? String ?? "")]),
                Facts("Speech", [("Now", yes(s["playing"]) ? "playing" : "quiet"), ("Speed", "\(Int(s["hz"] as? Double ?? 0)) Hz"), ("Reading, writing", String(format: "$%04X, $%04X", s["readFrom"] as? Int ?? 0, s["writeTo"] as? Int ?? 0)),
                                 ("To go", "\(s["left"] ?? 0)"), ("From the disc", yes(s["dma"]) ? "copying" : "no")]),
                Facts("Fader", [("Music, speech", "\((f["audio"] as? Int ?? 0) * 100 / 256)%, \((f["adpcm"] as? Int ?? 0) * 100 / 256)%")]),
                (c["arcade"] as? JSON).map { card in
                    Facts("Arcade Card", (card["ports"] as? [JSON] ?? []).enumerated().map { i, p in ("Port \(i + 1)", String(format: "$%06X + $%04X, by %d", p["base"] as? Int ?? 0, p["offset"] as? Int ?? 0, p["step"] as? Int ?? 0)) })
                }])
            nothing.isVisible = l.isEmpty
            asked.show(l.map { [($0["seconds"] as? Double ?? 0).formatted(.number.precision(.fractionLength(2))), $0["name"] as? String ?? "", $0["hex"] as? String ?? ""] })
        }
        return both
    }
}

/// What a write to the picture's chip changes.
private enum WriteKind: String, CaseIterable {
    case colour = "Colours", scroll = "Scrolling", shape = "Shape", mode = "Control", memory = "Memory", other = "The rest"
    init(_ r: Int) {
        self = switch r {
        case 0x40: .colour
        case 7, 8, 0x27, 0x28: .scroll
        case 9...14, 0x29...0x2E, 0x41: .shape
        case 5, 6, 0x25, 0x26, 0x48...: .mode
        case 0...2, 0x20...0x22: .memory
        default: .other
        }
    }
    var paint: Paint { switch self { case .colour: Paint(1, 0.84, 0.1); case .scroll: Ink.cyan; case .shape: Paint(0.3, 0.85, 0.4); case .mode: Ink.pink; case .memory: Paint(1, 0.6, 0.1); case .other: Paint(1, 1, 1) } }
}

/// The last frame, with a dot wherever a register was written.
@MainActor
private final class RasterView {
    struct Write: Equatable, Sendable { var line: Int, dot: Int, x: Int, y: Int, register: Int, name: String, value: Int }
    struct Shot: Sendable { var image: CGImage?, shape = 1.0, writes: [Write], total: Int }
    private var writes: [Write] = [], selected: Int?, strength = 1.0
    private let picture = DotView(), table = Table(), total = Label("", style: "caption", "dim-label").xalign(0).wrap()
    private(set) var widget: Widget!

    init() {
        picture.area.expand()
        picture.over = { [unowned self] c, x, y in
            let across = Double(picture.image?.width ?? 0), down = picture.image?.height ?? 0
            for (i, w) in writes.enumerated() where (0..<down).contains(w.y) {
                // (Those at the sides are between the lines.)
                c.paint(WriteKind(w.register).paint, strength)
                c.circle(min(max(Double(w.x), 0), across) * x, (Double(w.y) + 0.5) * y, radius: i == selected ? 6 : 2.5)
                c.fill()
            }
        }
        let key = WrapBox(spacing: 12)
        for k in WriteKind.allCases {
            key.append(Box(.horizontal, spacing: 5) { DrawingArea(width: 9, height: 9) { c, _, _ in c.color(0, 0, 0, 0.4); c.circle(4.5, 4.5, radius: 4.5); c.fill(); c.paint(k.paint); c.circle(4.5, 4.5, radius: 3.7); c.fill() }.align(vertical: GTK_ALIGN_CENTER); Label(k.rawValue, style: "caption") })
        }
        let dots = Scale(value: 1, range: 0...1, step: 0.05) { [unowned self] in strength = $0; picture.area.queueDraw() }.drawValue(false).size(width: 130).tooltip("Dots")
        table.column("Line, dot", width: 90) { [unowned self] in "\(writes[$0].line), \(writes[$0].dot)" }
        table.column("Register", expand: true) { [unowned self] in writes[$0].name }
        table.column("Value", width: 60, monospace: true) { [unowned self] in String(format: "$%04X", writes[$0].value) }
        table.onSelectionChanged { [unowned self] in selected = $0.first; picture.area.queueDraw() }
        let left = Box(.vertical) { picture.area.style("screen"); Box(.horizontal, spacing: 12) { key.expand(horizontal: true); dots }.margin(10) }
        let right = Box(.vertical) { Box(.vertical, spacing: 10) { ChipsWindow.layers(); total }.margin(12); ScrolledWindow(table).expand() }.size(width: 310)
        widget = Paned(.horizontal, start: left, end: right, position: 700).resizes(start: true, end: false).keep(self)
        poll(widget, { 200 }, { { s in
            let l = s.object("picture_log", ["max": 3000]), p = s.picture()
            let w = (l["changes"] as? [JSON] ?? []).map { w in Write(line: w["line"] as? Int ?? 0, dot: w["dot"] as? Int ?? 0, x: w["x"] as? Int ?? 0, y: w["y"] as? Int ?? 0, register: w["register"] as? Int ?? 0, name: w["name"] as? String ?? "", value: w["value"] as? Int ?? 0) }
            return Shot(image: p.image, shape: 4.0 / 3 * Double(p.height) / Double(max(1, p.width)), writes: w, total: l["total"] as? Int ?? w.count)
        } }) { [unowned self] (s: Shot) in
            total.text = "\(s.total) writes to the picture’s chips last frame"
            if s.writes != writes { writes = s.writes; table.reload(count: writes.count) }
            picture.shape = s.shape
            picture.show(s.image)
        }
        widget.onUnmap { Machine.shared.host?.send { _ = try? $0.command("options", ["logPicture": false]) } }
    }
}
