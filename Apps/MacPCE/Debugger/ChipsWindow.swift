import PceKit
import SwiftUI

/// Everything inside: the picture and what changes on its way down, the
/// sound, and the CD unit.
struct ChipsWindow: View {
    enum Tab: String, CaseIterable, Identifiable { case raster = "Raster", sound = "Sound", disc = "CD-ROM²", everything = "The Rest"; var id: Self { self } }
    @State private var machine = Machine.shared
    @State private var tab: Tab
    init(tab: Tab = .raster) { _tab = State(initialValue: tab) }
    private var d: DebuggerModel { machine.debugger }

    var body: some View {
        let _ = d.hardwareNumber
        Group {
            switch tab {
            case .raster: RasterView(h: d.hardware)
            case .sound: SoundView(h: d.hardware)
            case .disc: DiscView(h: d.hardware)
            case .everything:
                ScrollView { HStack(alignment: .top, spacing: 40) { PictureRows(h: d.hardware); VStack(alignment: .leading, spacing: 16) { ChipColumns(h: d.hardware); InterruptRows(h: d.hardware) } }.padding(20) }
            }
        }
        .frame(minWidth: 760, maxWidth: .infinity, minHeight: 480, maxHeight: .infinity)
        .navigationTitle("Hardware")
        .navigationSubtitle(machine.isOn ? machine.paused ? "Paused" : "Running" : "The console’s off")
        .toolbar { ToolbarItem(placement: .principal) { Picker("Show", selection: $tab) { ForEach(Tab.allCases) { Text($0.rawValue).tag($0) } }.pickerStyle(.segmented) } }
        .onAppear { d.watchers += 1; d.wantsHardware += 1; d.refresh() }
        .onDisappear { d.watchers -= 1; d.wantsHardware -= 1 }
        .disabled(!machine.isOn)
    }
}

/// Asks for something again and again, while it's looked at.
struct Polling<T: Sendable>: ViewModifier {
    let every: Duration
    let ask: @Sendable (Pce) throws -> T
    let take: (T) -> Void
    func body(content: Content) -> some View {
        content.task(id: Machine.shared.consoles) {
            while !Task.isCancelled {
                if let v = try? await Machine.shared.host?.answer(ask), !Task.isCancelled { take(v) }
                try? await Task.sleep(for: every)
            }
        }
    }
}
extension View {
    func polling<T: Sendable>(_ every: Duration, _ ask: @escaping @Sendable (Pce) throws -> T, _ take: @escaping (T) -> Void) -> some View { modifier(Polling(every: every, ask: ask, take: take)) }
}

private func part(_ h: JSON, _ k: String) -> JSON { h[k] as? JSON ?? [:] }
private func names(_ v: Any?) -> String { let l = v as? [String] ?? []; return l.isEmpty ? "none" : l.joined(separator: ", ") }
private func yes(_ v: Any?) -> Bool { v as? Bool ?? false }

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
    var colour: Color { switch self { case .colour: .yellow; case .scroll: .cyan; case .shape: .green; case .mode: .pink; case .memory: .orange; case .other: .white } }
}

/// The last frame, with a dot wherever a register was written.
private struct RasterView: View {
    let h: JSON
    struct Write: Identifiable, Sendable { var id: Int, line: Int, dot: Int, x: Int, y: Int, register: Int, name: String, value: Int }
    struct Shot: Sendable { var image: CGImage?, width: Int, lines: Int, writes: [Write], total: Int }
    @State private var shot: Shot?
    @State private var dots = 1.0
    @State private var selection: Int?
    var body: some View {
        HSplitView {
            VStack(spacing: 0) {
                GeometryReader { g in
                    ZStack(alignment: .topLeading) {
                        if let s = shot, let i = s.image {
                            Image(decorative: i, scale: 1).resizable().interpolation(.none)
                            Canvas { c, size in
                                let (x, y) = (size.width / Double(max(1, s.width)), size.height / Double(s.lines))
                                for w in s.writes where (0..<s.lines).contains(w.y) {
                                    // (Those at the sides are between the lines.)
                                    let r = w.id == selection ? 6.0 : 2.5, px = min(max(0, Double(w.x) * x), size.width) - r
                                    c.fill(Path(ellipseIn: CGRect(x: px, y: (Double(w.y) + 0.5) * y - r, width: r * 2, height: r * 2)), with: .color(WriteKind(w.register).colour))
                                }
                            }.opacity(dots)
                        }
                    }.frame(width: g.size.width, height: g.size.height)
                }.aspectRatio(4 / 3, contentMode: .fit).frame(maxWidth: .infinity, maxHeight: .infinity).background(.black)
                HStack {
                    ForEach(WriteKind.allCases, id: \.self) { k in Label { Text(k.rawValue) } icon: { Circle().fill(k.colour).frame(width: 9, height: 9) }.font(.caption) }
                    Spacer()
                    Slider(value: $dots, in: 0...1) { Text("Dots") }.frame(width: 150)
                }.padding(10)
            }.frame(minWidth: 460, maxWidth: .infinity)
            VStack(alignment: .leading, spacing: 0) {
                VStack(alignment: .leading, spacing: 10) {
                    LayerSwitches()
                    Text("\(shot?.total ?? 0) writes to the picture’s chips last frame").font(.caption).foregroundStyle(.secondary)
                }.padding(12)
                Table(shot?.writes ?? [], selection: $selection) {
                    TableColumn("Line, dot") { w in Text("\(w.line), \(w.dot)").monospacedDigit() }.width(70)
                    TableColumn("Register") { w in Text(w.name) }.width(130)
                    TableColumn("Value") { w in Text(String(format: "$%04X", w.value)).monospaced() }.width(48)
                }
            }.frame(minWidth: 280, idealWidth: 310, maxWidth: 380)
        }
        .polling(.milliseconds(200), { s in
            let l = s.object("picture_log", ["max": 3000]), p = s.picture()
            let w = (l["changes"] as? [JSON] ?? []).enumerated().map { i, w in
                Write(id: i, line: w["line"] as? Int ?? 0, dot: w["dot"] as? Int ?? 0, x: w["x"] as? Int ?? 0, y: w["y"] as? Int ?? 0, register: w["register"] as? Int ?? 0, name: w["name"] as? String ?? "", value: w["value"] as? Int ?? 0)
            }
            return Shot(image: p.image, width: p.width, lines: p.height, writes: w, total: l["total"] as? Int ?? w.count)
        }, { shot = $0 })
        .onDisappear { Machine.shared.host?.send { _ = try? $0.command("options", ["logPicture": false]) } }
    }
}

/// The background and the sprites, to take away and put back.
struct LayerSwitches: View {
    @State private var machine = Machine.shared
    var body: some View {
        let two = machine.console.hasPrefix("Super")
        ChipGroup("Layers") {
            HStack(spacing: 5) {
                ForEach(Array((two ? ["Background", "Sprites", "Second", "Its Sprites"] : ["Background", "Sprites"]).enumerated()), id: \.offset) { i, n in
                    let off = machine.hiddenLayers >> i & 1 == 1
                    Button { machine.hide(layers: machine.hiddenLayers ^ 1 << i) } label: { Text(n).font(.caption.bold()).strikethrough(off).foregroundStyle(off ? .red : .primary).padding(.horizontal, 6).padding(.vertical, 4).background(.quaternary, in: RoundedRectangle(cornerRadius: 5)) }
                        .buttonStyle(.plain).help(off ? "Draw \(n) again" : "Don’t draw \(n)")
                }
            }
        }
    }
}

struct PictureRows: View {
    let h: JSON
    var body: some View {
        let p = part(h, "picture")
        ChipGroup("The Picture") {
            ChipRow("Size", "\(p["width"] ?? 0) × \(p["height"] ?? 0)")
            ChipRow("Line, dot", "\(p["line"] ?? 0) of \(p["lines"] ?? 0), \(p["dot"] ?? 0)")
            ChipRow("Frame", "\(p["frame"] ?? 0)")
            ChipRow("Dots", "\((p["dotClock"] as? Double ?? 0).formatted()) MHz")
            ChipRow("Colours", yes(p["grey"]) ? "greys" : "512")
            swatch("Backdrop", p["backdrop"])
            swatch("Border", p["border"])
            if let v = h["priority"] as? JSON {
                ChipRow("Windows", (v["windows"] as? [Int] ?? []).map(String.init).joined(separator: ", "))
                ChipRow("Priority", (v["priority"] as? [Int] ?? []).map { String(format: "$%02X", $0) }.joined(separator: " "))
                ChipRow("ST0 to ST2 go to", yes(v["stSecond"]) ? "the second chip" : "the first chip")
            }
        }
        ForEach(Array((h["chips"] as? [JSON] ?? []).enumerated()), id: \.offset) { _, c in VideoChip(c: c) }
    }
    private func swatch(_ name: String, _ v: Any?) -> some View {
        let c = Int(u32(v))
        return HStack {
            Text(name).foregroundStyle(.secondary)
            Spacer()
            RoundedRectangle(cornerRadius: 3).fill(colour((c & 0xFF) << 16 | c & 0xFF00 | c >> 16 & 0xFF)).frame(width: 26, height: 13)
        }.font(.callout)
    }
}

private struct VideoChip: View {
    let c: JSON
    var body: some View {
        let d = part(c, "display"), i = part(c, "interrupts"), s = part(c, "status"), m = part(c, "dma")
        let n = { (l: Any?) in (l as? [Int] ?? [0, 0]).map(String.init) }
        ChipGroup(c["name"] as? String == "VDC" ? "HuC6270" : "The Second HuC6270") {
            ChipRow("Showing", [yes(c["background"]) ? "background" : nil, yes(c["sprites"]) ? "sprites" : nil].compactMap { $0 }.joined(separator: " and ").ifEmpty("nothing"))
            ChipRow("Display", n(d["size"]).joined(separator: " × "))
            ChipRow("Map", n(c["map"]).joined(separator: " × ") + " tiles")
            ChipRow("Scrolled", n(c["scroll"]).joined(separator: ", "))
            ChipRow("Raster line", "\(c["raster"] ?? 0)\(yes(i["raster"]) ? ", stops at \(i["rasterLine"] ?? 0)" : "")")
            ChipRow("Interrupts", names([("vblank", "vblank"), ("raster", "raster"), ("collision", "collision"), ("overflow", "overflow"), ("spritesCopied", "sprites copied"), ("copied", "copied")].filter { yes(i[$0.0]) }.map(\.1)))
            ChipRow("It’s seen", names([("vblank", "vblank"), ("raster", "raster"), ("collision", "collision"), ("overflow", "too many sprites"), ("spritesCopied", "sprites copied"), ("copied", "copied")].filter { yes(s[$0.0]) }.map(\.1)))
            ChipRow("Sprites from", String(format: "$%04X, ", c["spriteTable"] as? Int ?? 0) + (m["sprites"] as? String ?? ""))
            ChipRow("Copying", yes(m["copying"]) ? String(format: "$%04X to $%04X, %d words", m["from"] as? Int ?? 0, m["to"] as? Int ?? 0, m["length"] as? Int ?? 0) : "nothing")
        }
    }
}

/// Every register, as it was last written.
private struct ChipColumns: View {
    let h: JSON
    var body: some View {
        ForEach(Array((h["chips"] as? [JSON] ?? []).enumerated()), id: \.offset) { _, c in
            ChipGroup("\(c["name"] as? String ?? "") Registers") {
                LazyVGrid(columns: [GridItem(.flexible(), spacing: 18), GridItem(.flexible())], spacing: 3) {
                    ForEach(Array((c["registers"] as? [JSON] ?? []).enumerated()), id: \.offset) { _, r in ChipRow(r["name"] as? String ?? "", String(format: "$%04X", r["value"] as? Int ?? 0)) }
                }
            }
        }
    }
}

struct InterruptRows: View {
    let h: JSON
    var body: some View {
        let t = part(h, "timer")
        ChipGroup("Interrupts") {
            ForEach(Array((part(h, "interrupts")["list"] as? [JSON] ?? []).enumerated()), id: \.offset) { _, i in
                let name = i["name"] as? String ?? ""
                ChipRow(["IRQ1": "Video, IRQ1", "IRQ2": "CD, IRQ2"][name] ?? "Timer", "\(yes(i["disabled"]) ? "off" : "on")\(yes(i["asking"]) ? ", waiting" : "")")
            }
            ChipRow("The timer’s at", yes(t["on"]) ? "\(t["count"] ?? 0) of \(t["reload"] ?? 0), \((t["hz"] as? Double ?? 0).formatted(.number.precision(.fractionLength(0)))) Hz" : "off")
        }
        ChipGroup("Controllers") {
            ForEach(Array((h["pads"] as? [JSON] ?? []).enumerated()), id: \.offset) { n, p in
                if n == 0 || yes(h["tap"]) { ChipRow("Player \(n + 1), \(["pad": "two buttons", "pad6": "six buttons", "mouse": "a mouse"][p["kind"] as? String ?? ""] ?? "nothing")", names(p["buttons"])) }
            }
            ChipRow("Multitap", yes(h["tap"]) ? "in" : "no")
        }
        if let b = h["cardBank"] as? Int { ChipGroup("The HuCard") { ChipRow("Its upper half shows", "part \(b + 1) of 4") } }
    }
}

/// The six voices, and the CD unit's two, to look at and to silence.
struct VoicesView: View {
    let h: JSON
    var compact = false
    private static let short = ["1", "2", "3", "4", "5", "6", "AD", "CD"]
    var body: some View {
        let l = part(h, "sound")["voices"] as? [JSON] ?? []
        Text(compact ? "Click a voice to silence it." : "Six that play a wave of 32 steps, the last two of which can be noise instead; and the CD unit’s speech and music. Click one to silence it.").font(.caption).foregroundStyle(.secondary)
        HStack(spacing: compact ? 4 : 14) {
            ForEach(Array(l.enumerated()), id: \.offset) { n, v in
                let muted = yes(v["muted"]), kind = v["kind"] as? String ?? "", name = v["name"] as? String ?? ""
                let level = Double(v["level"] as? Int ?? 0) / 1023
                Button { Machine.shared.mute(voices: l.enumerated().reduce(0) { $0 | (yes($1.element["muted"]) ? 1 << $1.offset : 0) } ^ 1 << n) } label: {
                    VStack(spacing: 3) {
                        ZStack(alignment: .bottom) {
                            RoundedRectangle(cornerRadius: 4).fill(.quaternary)
                            RoundedRectangle(cornerRadius: 4).fill(muted ? Color.gray : kind == "wave" ? Theme.orange : kind == "noise" || kind == "direct" ? Theme.amber : Theme.red).frame(height: (compact ? 40 : 120) * min(1, max(0, level)))
                        }.frame(height: compact ? 40 : 120)
                        Text(compact ? Self.short[min(n, 7)] : name).font(.caption.bold()).lineLimit(1).minimumScaleFactor(0.7).strikethrough(muted).foregroundStyle(muted ? .red : .primary)
                    }.contentShape(Rectangle())
                }.buttonStyle(.plain).help(name).accessibilityLabel("\(name)\(muted ? ", silenced" : "")")
            }
        }
    }
}

/// A wave's 32 steps, from 0 to 31.
private struct WaveShape: Shape {
    let wave: [Int]
    func path(in r: CGRect) -> Path {
        var p = Path()
        for (i, v) in wave.enumerated() {
            let (x, y) = (r.minX + r.width * Double(i) / Double(wave.count), r.maxY - r.height * Double(v) / 31)
            if i == 0 { p.move(to: CGPoint(x: x, y: y)) } else { p.addLine(to: CGPoint(x: x, y: y)) }
            p.addLine(to: CGPoint(x: r.minX + r.width * Double(i + 1) / Double(wave.count), y: y))
        }
        return p
    }
}

private struct SoundView: View {
    let h: JSON
    var body: some View {
        let s = part(h, "sound"), all = s["voices"] as? [JSON] ?? [], lfo = part(s, "lfo"), balance = s["balance"] as? [Int] ?? [0, 0]
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                VoicesView(h: h)
                HStack(alignment: .top, spacing: 40) {
                    Grid(alignment: .leading, horizontalSpacing: 18, verticalSpacing: 7) {
                        GridRow { ForEach(["Voice", "Now", "Wave", "Pitch", "Loudness", "Left, right"], id: \.self) { Text($0).foregroundStyle(.secondary) } }
                        Divider()
                        ForEach(Array(all.enumerated()), id: \.offset) { _, v in
                            let kind = v["kind"] as? String ?? "", on = v["phase"] as? String == "on", side = v["balance"] as? [Int] ?? v["volume"] as? [Int] ?? [0, 0], hz = v["hz"] as? Double ?? 0
                            GridRow {
                                Text(v["name"] as? String ?? "")
                                Text(!on ? "off" : ["wave": yes(v["bent"]) ? "bent by 2" : "a wave", "noise": "noise", "direct": "samples", "adpcm": "speech", "disc": "playing"][kind] ?? kind)
                                if let w = v["wave"] as? [Int] { WaveShape(wave: w).stroke(on ? Theme.orange : .secondary, lineWidth: 1.3).frame(width: 96, height: 26) } else { Text("") }
                                Text(hz > 0 && on ? "\(Int(hz)) Hz" : "").monospacedDigit()
                                Text((v["loudness"] as? Int).map(String.init) ?? "").monospacedDigit()
                                Text("\(side[0]), \(side[1])").monospacedDigit()
                            }.font(.callout)
                        }
                    }
                    ChipGroup("All Together") {
                        ChipRow("Left, right", "\(balance[0]), \(balance[1])")
                        ChipRow("Voice 2 bends voice 1", yes(lfo["on"]) ? "yes" : "no")
                        if yes(lfo["on"]) { ChipRow("Rate, depth", "\(lfo["rate"] ?? 0), \(lfo["depth"] ?? 0)") }
                    }.frame(maxWidth: 260)
                }
            }.padding(20)
        }
    }
}

private struct DiscView: View {
    let h: JSON
    var body: some View {
        if let c = h["cd"] as? JSON {
            let a = part(c, "audio"), s = part(c, "adpcm"), f = part(c, "fader")
            ScrollView {
                HStack(alignment: .top, spacing: 40) {
                    VStack(alignment: .leading, spacing: 20) {
                        ChipGroup("The Drive") {
                            ChipRow("Now", c["phase"] as? String ?? "")
                            ChipRow("At", c["place"] as? String ?? "")
                            ChipRow("Sectors to read", "\(c["left"] ?? 0)")
                            ChipRow("Read so far", "\(c["reads"] ?? 0)")
                            ChipRow("Backup memory", yes(c["locked"]) ? "locked" : "open")
                        }
                        ChipGroup("Music") {
                            ChipRow("Now", a["state"] as? String ?? "")
                            ChipRow("Track", "\(a["track"] ?? 0)")
                            ChipRow("At", a["place"] as? String ?? "")
                        }
                        ChipGroup("Speech") {
                            ChipRow("Now", yes(s["playing"]) ? "playing" : "quiet")
                            ChipRow("Speed", "\(Int(s["hz"] as? Double ?? 0)) Hz")
                            ChipRow("Reading, writing", String(format: "$%04X, $%04X", s["readFrom"] as? Int ?? 0, s["writeTo"] as? Int ?? 0))
                            ChipRow("To go", "\(s["left"] ?? 0)")
                            ChipRow("From the disc", yes(s["dma"]) ? "copying" : "no")
                        }
                        ChipGroup("Fader") {
                            ChipRow("Music, speech", "\((f["audio"] as? Int ?? 0) * 100 / 256)%, \((f["adpcm"] as? Int ?? 0) * 100 / 256)%")
                        }
                        if let card = c["arcade"] as? JSON {
                            ChipGroup("Arcade Card") {
                                ForEach(Array((card["ports"] as? [JSON] ?? []).enumerated()), id: \.offset) { i, p in
                                    ChipRow("Port \(i + 1)", String(format: "$%06X + $%04X, by %d", p["base"] as? Int ?? 0, p["offset"] as? Int ?? 0, p["step"] as? Int ?? 0))
                                }
                            }
                        }
                    }.frame(width: 300)
                    ChipGroup("What It’s Been Asked") {
                        let l = c["history"] as? [JSON] ?? []
                        if l.isEmpty { Text("Nothing yet").foregroundStyle(.secondary) }
                        Grid(alignment: .leading, horizontalSpacing: 18, verticalSpacing: 4) {
                            ForEach(Array(l.enumerated()), id: \.offset) { _, x in
                                GridRow {
                                    Text((x["seconds"] as? Double ?? 0).formatted(.number.precision(.fractionLength(2)))).foregroundStyle(.secondary)
                                    Text(x["name"] as? String ?? "")
                                    Text(x["hex"] as? String ?? "").monospaced().foregroundStyle(.secondary)
                                }.font(.callout).monospacedDigit()
                            }
                        }
                    }
                }.frame(maxWidth: .infinity, alignment: .leading).padding(20)
            }
        } else {
            ContentUnavailableView("No disc", systemImage: "opticaldisc", description: Text("Open a CD-ROM² disc, and this is where the drive, its music and its speech are."))
        }
    }
}

private extension String { func ifEmpty(_ s: String) -> String { isEmpty ? s : self } }
