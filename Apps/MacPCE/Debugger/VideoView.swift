import PceKit
import SwiftUI

/// Video memory as it is now: the map whole, its tiles, the
/// sprites and the colours. A SuperGrafx has two of each but the last.
struct VideoView: View {
    enum Tab: String, CaseIterable, Identifiable { case maps = "Map", tiles = "Tiles", patterns = "Patterns", sprites = "Sprites", colours = "Colours"; var id: Self { self } }
    struct Drawn: Sendable { var image: CGImage?, width = 0, height = 0 }
    struct Sprite: Identifiable, Sendable { var id: Int, x: Int, y: Int, width: Int, height: Int, address: Int, palette: Int, front: Bool, flips: String, visible: Bool }
    struct Info: Sendable { var width = 256, height = 224, map = [64, 32], scroll = [0, 0], two = false, ready = false, sprites: [Sprite] = [], colours: [Int] = [], raw: [Int] = [] }
    @State private var machine = Machine.shared
    @State private var tab: Tab
    @State private var drawn = Drawn()
    @State private var info = Info()
    /// Which video chip
    @State private var chip = 0
    @State private var address = 0
    @State private var palette = 0
    @State private var zoom = 2.0
    @State private var frame = true
    @State private var selected: Int?
    @State private var chosen = 0
    @State private var at: CGPoint?
    /// The console it last showed.
    @MainActor private(set) static weak var answered: EmulatorHost?
    init(tab: Tab = .maps) { _tab = State(initialValue: tab) }

    private var what: (String, [String: any Sendable]) {
        switch tab {
        case .maps: ("map", ["chip": chip])
        case .tiles: ("tiles", ["chip": chip, "address": address, "palette": palette, "columns": 32, "rows": 64])
        case .patterns: ("patterns", ["chip": chip, "address": address, "palette": palette, "columns": 16, "rows": 32])
        case .sprites: ("sprites", ["chip": chip])
        case .colours: ("palette", [:])
        }
    }

    var body: some View {
        HSplitView {
            Group { if tab == .colours { colours } else { picture } }
                .frame(minWidth: 460, maxWidth: .infinity, minHeight: 420, maxHeight: .infinity).background(Color(white: 0.12))
            side.frame(minWidth: 290, idealWidth: 310, maxWidth: 380)
        }
        .navigationTitle("Video Memory")
        .navigationSubtitle(subtitle)
        .toolbar {
            ToolbarItem(placement: .principal) { Picker("Show", selection: $tab) { ForEach(Tab.allCases) { Text($0.rawValue).tag($0) } }.pickerStyle(.segmented) }
            ToolbarItem { Picker("Zoom", selection: $zoom) { ForEach([0.5, 1, 2, 3, 4], id: \.self) { Text("\($0.formatted())×").tag($0) } } }
            ToolbarItem { Button { copy() } label: { Label("Copy", systemImage: "doc.on.doc") }.help("Copy the picture") }
        }
        .onChange(of: machine.consoles) { (drawn, info, selected, address, palette, chip) = (Drawn(), Info(), nil, 0, 0, 0) }
        .task(id: "\(machine.consoles) \(tab) \(chip) \(address) \(palette)") {
            while !Task.isCancelled {
                let (w, a) = what, c = chip
                let h = machine.host
                if let r = try? await h?.answer({ s in (Self.draw(s, w, a), Self.look(s, c)) }) {
                    if Task.isCancelled { return }
                    Self.answered = h
                    (drawn, info) = r
                }
                try? await Task.sleep(for: .milliseconds(machine.paused ? 300 : 100))
            }
        }
        .overlay { if !machine.isOn { ContentUnavailableView("The console’s off", systemImage: "power") } }
    }

    nonisolated private static func draw(_ s: Pce, _ what: String, _ a: [String: any Sendable]) -> Drawn {
        guard let p = s.picture(of: what, a) else { return Drawn() }
        return Drawn(image: CGImage.pixels(p.pixels, width: p.width, height: p.height, alpha: true), width: p.width, height: p.height)
    }
    nonisolated private static func look(_ s: Pce, _ chip: Int) -> Info {
        let chips = s.object("hardware")["chips"] as? [JSON] ?? [], c = chips.indices.contains(chip) ? chips[chip] : [:]
        let size = (c["display"] as? JSON)?["size"] as? [Int] ?? [256, 224]
        var i = Info(width: size[0], height: size[1], map: c["map"] as? [Int] ?? [64, 32], scroll: c["scroll"] as? [Int] ?? [0, 0], two: chips.count > 1, ready: true)
        i.sprites = s.list("sprites", ["chip": chip]).map { d in
            let n = { (k: String) in d[k] as? Int ?? 0 }
            let f = (d["flipX"] as? Bool == true ? "↔" : "") + (d["flipY"] as? Bool == true ? "↕" : "")
            return Sprite(id: n("number"), x: n("x"), y: n("y"), width: n("width"), height: n("height"), address: n("address"), palette: n("palette"), front: d["front"] as? Bool ?? false, flips: f, visible: d["visible"] as? Bool ?? false)
        }
        i.colours = (s.picture(of: "palette")?.pixels ?? []).map { Int($0 & 0xFF) << 16 | Int($0 & 0xFF00) | Int($0 >> 16 & 0xFF) }
        let hex = Array((s.object("peek", ["space": "palette", "address": 0, "length": 1024])["hex"] as? String ?? "").filter(\.isHexDigit))
        i.raw = stride(from: 0, to: hex.count - 3, by: 4).map { Int(String(hex[$0 + 2..<$0 + 4]) + String(hex[$0..<$0 + 2]), radix: 16) ?? 0 }
        return i
    }

    private var subtitle: String {
        guard machine.isOn else { return "" }
        guard let p = at, tab != .colours else { return !info.ready ? "" : "\(info.width) × \(info.height)" }
        let (x, y) = (Int(p.x), Int(p.y))
        switch tab {
        case .tiles:
            let at = address + (y / 8 * 32 + x / 8) * 16
            return String(format: "Tile $%03X, at $%04X", at >> 4 & 0xFFF, at & 0xFFFF)
        case .patterns:
            let at = address + (y / 16 * 16 + x / 16) * 64
            return String(format: "Pattern $%03X, at $%04X", at >> 6 & 0x3FF, at & 0xFFFF)
        case .maps: return "Tile \(x / 8), \(y / 8), at " + String(format: "$%04X", y / 8 * info.map[0] + x / 8)
        case .sprites: return "Sprite \(y / max(1, drawn.height / 4) * 16 + x / max(1, drawn.width / 16))"
        default: return "\(x), \(y)"
        }
    }

    private var picture: some View {
        ScrollView([.horizontal, .vertical]) {
            ZStack(alignment: .topLeading) {
                if let i = drawn.image { Image(decorative: i, scale: 1).resizable().interpolation(.none).frame(width: Double(drawn.width) * zoom, height: Double(drawn.height) * zoom) }
                if tab == .maps, frame { screen }
                if tab == .sprites, let n = selected {
                    let (w, h) = (Double(drawn.width) / 16 * zoom, Double(drawn.height) / 4 * zoom)
                    Rectangle().strokeBorder(.tint, lineWidth: 2).frame(width: w, height: h).offset(x: Double(n % 16) * w, y: Double(n / 16) * h)
                }
            }
            .background(Color(white: 0.2))
            .contentShape(Rectangle())
            .onContinuousHover { if case .active(let p) = $0 { at = CGPoint(x: p.x / zoom, y: p.y / zoom) } else { at = nil } }
            .onTapGesture { p in
                if tab == .sprites, drawn.width > 0 { selected = min(63, Int(p.y / zoom) / max(1, drawn.height / 4) * 16 + Int(p.x / zoom) / max(1, drawn.width / 16)) }
            }
            .clipped()
            .padding(16)
        }.defaultScrollAnchor(.topLeading)
    }

    /// What of the map's on the screen: it goes round.
    private var screen: some View {
        let s = info.scroll, w = max(1, drawn.width), h = max(1, drawn.height)
        let x = ((s[0] % w) + w) % w, y = ((s[1] % h) + h) % h
        return ForEach(0..<4) { i in
            Rectangle().strokeBorder(.yellow, lineWidth: 1.5).frame(width: Double(info.width) * zoom, height: Double(info.height) * zoom).offset(x: Double(x - i % 2 * w) * zoom, y: Double(y - i / 2 * h) * zoom)
        }.allowsHitTesting(false)
    }

    private var colours: some View {
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 2), count: 32), spacing: 2) {
            ForEach(Array(info.colours.enumerated()), id: \.offset) { n, c in
                RoundedRectangle(cornerRadius: 3).fill(colour(c)).aspectRatio(1, contentMode: .fit)
                    .overlay { if n == chosen { RoundedRectangle(cornerRadius: 3).strokeBorder(.white, lineWidth: 2.5) } }
                    .onTapGesture { chosen = n }.accessibilityLabel("Colour \(n)")
            }
        }.padding(20)
    }

    @ViewBuilder private var side: some View {
        switch tab {
        case .maps:
            Form {
                Section {
                    which
                    LabeledContent("Tiles", value: "\(info.map[0]) × \(info.map[1])")
                    LabeledContent("Scrolled", value: "\(info.scroll[0]), \(info.scroll[1])")
                    LabeledContent("On the screen", value: "\(info.width) × \(info.height)")
                    Toggle("Show what’s on the screen", isOn: $frame)
                }
                Section { LayerSwitches() } footer: { Text("The yellow frame’s where it’s scrolled to now. A program can move it on the way down, and many do.").foregroundStyle(.secondary) }
            }.formStyle(.grouped)
        case .tiles, .patterns:
            let page = tab == .tiles ? 0x200 : 0x400
            Form {
                Section {
                    which
                    LabeledContent("From", value: String(format: "$%04X", address))
                    Stepper("A page", value: $address, in: 0...0x7000, step: 0x1000)
                    Stepper("A row", value: $address, in: 0...0x8000 - page, step: page)
                    Picker("Palette", selection: $palette) { ForEach(0..<16) { Text("\($0)").tag($0) } }
                }
                Section { Text(tab == .tiles ? "What the background’s made of, 8 dots by 8. The map says which of its sixteen palettes each is drawn with." : "What sprites are made of, 16 dots by 16. A sprite’s up to two across and four down, with one of sixteen palettes of its own.").foregroundStyle(.secondary) }
            }.formStyle(.grouped)
        case .sprites:
            Table(info.sprites, selection: $selected) {
                TableColumn("") { s in Text("\(s.id)").foregroundStyle(s.visible ? .primary : .tertiary) }.width(26)
                TableColumn("Where") { s in Text("\(s.x), \(s.y)").foregroundStyle(s.visible ? .primary : .tertiary) }.width(80)
                TableColumn("Size") { s in Text("\(s.width)×\(s.height)") }.width(42)
                TableColumn("At") { s in Text(String(format: "$%04X", s.address)).monospaced() }.width(48)
                TableColumn("Pal") { s in Text("\(s.palette)") }.width(24)
                TableColumn("") { s in Text(s.flips) }.width(24)
            }.monospacedDigit()
        case .colours:
            Form {
                Section("Colour \(chosen)") {
                    let c = info.colours.indices.contains(chosen) ? info.colours[chosen] : 0, k = info.raw.indices.contains(chosen) ? info.raw[chosen] : 0
                    RoundedRectangle(cornerRadius: 8).fill(colour(c)).frame(height: 70)
                    LabeledContent("Red, green, blue", value: "\(k >> 3 & 7), \(k >> 6 & 7), \(k & 7)")
                    LabeledContent("As it’s kept", value: String(format: "$%04X", k))
                    ColorPicker("Change it", selection: Binding(get: { colour(c) }, set: { change($0) }), supportsOpacity: false)
                }
                Section { Text("\(chosen < 256 ? "The background’s" : "The sprites’") palette \(chosen / 16 % 16), colour \(chosen % 16)." + (chosen % 16 == 0 ? " Colour 0 is clear, so \(chosen == 0 ? "this is what’s behind everything" : chosen == 256 ? "this one’s only seen in the border" : "this one’s never seen")." : "")).foregroundStyle(.secondary) }
            }.formStyle(.grouped)
        }
    }

    /// The SuperGrafx has two.
    @ViewBuilder private var which: some View {
        if info.two { Picker("Chip", selection: $chip) { Text("First").tag(0); Text("Second").tag(1) }.pickerStyle(.segmented) }
    }

    private func change(_ c: Color) {
        guard let n = NSColor(c).usingColorSpace(.sRGB) else { return }
        let v = [n.blueComponent, n.redComponent, n.greenComponent].enumerated().reduce(0) { $0 | Int(($1.element * 7).rounded()) << ($1.offset * 3) }
        machine.debugger.run("poke", ["space": "palette", "address": chosen * 2, "value": v, "size": 2])
    }
    private func copy() {
        guard let i = drawn.image else { return }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.writeObjects([NSImage(cgImage: i, size: .zero)])
    }
}

func colour(_ rgb: Int) -> Color { Color(red: Double(rgb >> 16 & 255) / 255, green: Double(rgb >> 8 & 255) / 255, blue: Double(rgb & 255) / 255) }
