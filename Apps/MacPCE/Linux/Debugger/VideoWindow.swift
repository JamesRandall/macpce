import PceKit
import CGtk
import Foundation

/// Video memory as it is now: the map whole, its tiles, the
/// sprites and the colours. A SuperGrafx has two of each but the last.
@MainActor
enum VideoWindow {
    enum Tab: String, CaseIterable { case maps = "Map", tiles = "Tiles", patterns = "Patterns", sprites = "Sprites", colours = "Colours" }
    /// The console it last showed.
    fileprivate(set) static weak var answered: EmulatorHost?
    static func make() -> Window { make(.maps) }
    static func make(_ tab: Tab) -> Window { VideoView(tab).window }
}

@MainActor
private final class VideoView {
    struct Sprite: Equatable, Sendable { var id: Int, x: Int, y: Int, width: Int, height: Int, address: Int, palette: Int, front: Bool, flips: String, visible: Bool }
    struct Info: Sendable { var width = 256, height = 224, map = [64, 32], scroll = [0, 0], two = false, ready = false, sprites: [Sprite] = [], colours: [Int] = [], raw: [Int] = [] }
    private var m: Machine { .shared }
    private var tab: VideoWindow.Tab { didSet { changed() } }
    /// Which video chip
    private var chip = 0 { didSet { whiches.forEach { $0.selected = chip } } }
    private var info = Info(), address = 0, palette = 0, frame = true, chosen = 0
    private var selected: Int?, at: (x: Int, y: Int)?
    private let picture = DotView(), title = WindowTitle("Video Memory"), left = Stack(), right = Stack(), consoleOff = StatusPage(icon: "system-shutdown-symbolic", title: "The console’s off")
    private let facts = FactsView(), sprites = Table(), swatches: DrawingArea, one: DrawingArea, colourFacts = FactsView(), colourNote = Label("", style: "dim-label").xalign(0).wrap()
    private let from = Label("", style: "numeric"), palettes = DropDown((0..<16).map { "\($0)" }), tilesNote = Label("", style: "dim-label").xalign(0).wrap(), picker = gtk_color_dialog_button_new(gtk_color_dialog_new())!
    private var whiches: [DropDown] = [], whichLines: [Widget] = []
    private var settingColour = false
    private(set) var window: Window!

    init(_ t: VideoWindow.Tab) {
        tab = t
        weak var me: VideoView?
        swatches = DrawingArea { c, w, h in me?.drawColours(c, w, h) }
        one = DrawingArea(height: 70) { c, w, h in if let me { c.paint(Paint(me.colour)); c.roundedRectangle(0, 0, w, h, radius: 8); c.fill() } }
        me = self
        picture.zoom = 2
        picture.over = { [unowned self] c, dot, _ in over(c, dot) }
        left.add(ScrolledWindow(picture.area.align(horizontal: GTK_ALIGN_CENTER, vertical: GTK_ALIGN_CENTER).margin(16)), name: "picture").add(swatches.margin(20), name: "colours").expand()
        left.style("video-back")
        sides()
        let zooms = [0.5, 1, 2, 3, 4], zoom = DropDown(zooms.map { "\($0.formatted())×" }, selected: 2) { [unowned self] in picture.zoom = zooms[$0] }.tooltip("Zoom")
        let group = ToggleGroup(VideoWindow.Tab.allCases.map(\.rawValue), selected: VideoWindow.Tab.allCases.firstIndex(of: t)!) { [unowned self] in tab = VideoWindow.Tab.allCases[$0] }
        let copy = Button(icon: "edit-copy-symbolic") { [unowned self] in if let i = picture.image?.png { Clipboard.setPNG(i) } }.tooltip("Copy the picture")
        let both = Paned(.horizontal, start: left, end: right.size(width: 310), position: 700).resizes(start: true, end: false)
        let bar = HeaderBar(title: title).start(group).end(copy).end(zoom)
        window = toolWindow("Video Memory", 1040, 700, header: bar, Overlay(both) { consoleOff }.expand())
        window.minimumSize(width: 820, height: 480)
        window.keep(self)

        let motion = MotionController()
        motion.onMotion { [unowned self] x, y in at = picture.dot(x, y); say() }
        motion.onLeave { [unowned self] in at = nil; say() }
        picture.area.add(motion)
        picture.area.onClick { [unowned self] _, x, y in
            guard tab == .sprites, let d = picture.dot(x, y) else { return }
            guard let i = picture.image else { return }
            selected = min(63, d.y / max(1, i.height / 4) * 16 + d.x / max(1, i.width / 16))
            sprites.select([selected!])
            picture.area.queueDraw()
        }
        swatches.onClick { [unowned self] _, x, y in
            if let (_, n) = places(Double(swatches.width)).first(where: { $0.0.contains(CGPoint(x: x, y: y)) }) { chosen = n; settle() }
        }
        window.track { [unowned self] in
            _ = m.consoles
            (info, selected, address, palette, chip) = (Info(), nil, 0, 0, 0)
            palettes.selected = 0
            consoleOff.isVisible = !m.isOn
            picture.show(nil)
            say()
        }
        poll(both, { Machine.shared.paused ? 300 : 100 }, { [unowned self] in
            let (w, a) = what, c = chip
            return { s in (w, a, Self.draw(s, w, a), Self.look(s, c)) }
        }) { [unowned self] (w: String, a: [String: Int], i: CGImage?, n: Info) in
            // (Something else may have been asked for since.)
            guard w == what.0, a == what.1 else { return }
            VideoWindow.answered = m.host
            if tab != .colours { picture.show(i) }
            let old = info.sprites
            info = n
            if n.sprites != old { sprites.reload(count: n.sprites.count) }
            settle()
        }
        changed()
    }

    private var what: (String, [String: Int]) {
        switch tab {
        case .maps: ("map", ["chip": chip])
        case .tiles: ("tiles", ["chip": chip, "address": address, "palette": palette, "columns": 32, "rows": 64])
        case .patterns: ("patterns", ["chip": chip, "address": address, "palette": palette, "columns": 16, "rows": 32])
        case .sprites: ("sprites", ["chip": chip])
        case .colours: ("palette", [:])
        }
    }
    nonisolated private static func draw(_ s: Pce, _ what: String, _ a: [String: Int]) -> CGImage? {
        s.picture(of: what, a).flatMap { CGImage.pixels($0.pixels, width: $0.width, height: $0.height, alpha: true) }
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

    /// Another tab, or another thing in it.
    private func changed() {
        at = nil
        left.visible = tab == .colours ? "colours" : "picture"
        // (Patterns have the same as tiles.)
        right.visible = (tab == .patterns ? .tiles : tab).rawValue
        picture.show(nil)
        settle()
    }
    private func say() {
        title.subtitle = !m.isOn ? "" : at.flatMap { p in
            switch tab {
            case .tiles: let a = address + (p.y / 8 * 32 + p.x / 8) * 16; return String(format: "Tile $%03X, at $%04X", a >> 4 & 0xFFF, a & 0xFFFF)
            case .patterns: let a = address + (p.y / 16 * 16 + p.x / 16) * 64; return String(format: "Pattern $%03X, at $%04X", a >> 6 & 0x3FF, a & 0xFFFF)
            case .maps: return "Tile \(p.x / 8), \(p.y / 8), at " + String(format: "$%04X", p.y / 8 * info.map[0] + p.x / 8)
            case .sprites: return picture.image.map { "Sprite \(p.y / max(1, $0.height / 4) * 16 + p.x / max(1, $0.width / 16))" }
            case .colours: return nil
            }
        } ?? (info.ready ? "\(info.width) × \(info.height)" : "")
    }
    /// Brings everything at the side up to date.
    private func settle() {
        say()
        picture.area.queueDraw()
        whichLines.forEach { $0.isVisible = info.two }
        switch tab {
        case .maps:
            facts.show([Facts("The Map", [("Tiles", "\(info.map[0]) × \(info.map[1])"), ("Scrolled", "\(info.scroll[0]), \(info.scroll[1])"), ("On the screen", "\(info.width) × \(info.height)")])])
        case .tiles, .patterns:
            from.text = String(format: "$%04X", address)
            tilesNote.text = tab == .tiles ? "What the background’s made of, 8 dots by 8. The map says which of its sixteen palettes each is drawn with."
                : "What sprites are made of, 16 dots by 16. A sprite’s up to two across and four down, with one of sixteen palettes of its own."
        case .sprites: break
        case .colours:
            let c = colour, k = info.raw.indices.contains(chosen) ? info.raw[chosen] : 0
            colourFacts.show([Facts("Colour \(chosen)", [("Red, green, blue", "\(k >> 3 & 7), \(k >> 6 & 7), \(k & 7)"), ("As it’s kept", String(format: "$%04X", k))])])
            colourNote.text = "\(chosen < 256 ? "The background’s" : "The sprites’") palette \(chosen / 16 % 16), colour \(chosen % 16)."
                + (chosen % 16 == 0 ? " Colour 0 is clear, so \(chosen == 0 ? "this is what’s behind everything" : chosen == 256 ? "this one’s only seen in the border" : "this one’s never seen")." : "")
            var v = GdkRGBA(red: Float(c >> 16 & 255) / 255, green: Float(c >> 8 & 255) / 255, blue: Float(c & 255) / 255, alpha: 1)
            settingColour = true
            if let now = gtk_color_dialog_button_get_rgba(cast(picker)), gdk_rgba_equal(now, &v) == 0 { gtk_color_dialog_button_set_rgba(cast(picker), &v) }
            settingColour = false
            swatches.queueDraw()
            one.queueDraw()
        }
    }

    /// What of the map's on the screen: it goes round. Or the sprite that's chosen.
    private func over(_ c: Cairo, _ dot: Double) {
        guard let i = picture.image else { return }
        if tab == .maps, frame {
            let (w, h) = (i.width, i.height), x = ((info.scroll[0] % w) + w) % w, y = ((info.scroll[1] % h) + h) % h
            c.rectangle(0, 0, Double(w) * dot, Double(h) * dot)
            c.clip()
            c.color(1, 0.85, 0.1)
            for i in 0..<4 {
                c.rectangle(Double(x - i % 2 * w) * dot + 0.75, Double(y - i / 2 * h) * dot + 0.75, Double(info.width) * dot - 1.5, Double(info.height) * dot - 1.5)
                c.stroke(width: 1.5)
            }
        }
        if tab == .sprites, let n = selected {
            let w = Double(i.width) / 16 * dot, h = Double(i.height) / 4 * dot
            c.accent(); c.rectangle(Double(n % 16) * w + 1, Double(n / 16) * h + 1, w - 2, h - 2); c.stroke(width: 2)
        }
    }

    // MARK: Colours

    private var colour: Int { info.colours.indices.contains(chosen) ? info.colours[chosen] : 0 }
    /// Thirty-two across.
    private func places(_ w: Double) -> [(CGRect, Int)] {
        let each = (w - 31 * 2) / 32
        return info.colours.indices.map { (CGRect(x: Double($0 % 32) * (each + 2), y: Double($0 / 32) * (each + 2), width: each, height: each), $0) }
    }
    private func drawColours(_ c: Cairo, _ w: Double, _ h: Double) {
        for (r, n) in places(w) {
            c.paint(Paint(info.colours[n]))
            c.roundedRectangle(r.minX, r.minY, r.width, r.height, radius: 3)
            c.fill()
            if n == chosen { c.color(1, 1, 1); c.roundedRectangle(r.minX + 1.25, r.minY + 1.25, r.width - 2.5, r.height - 2.5, radius: 3); c.stroke(width: 2.5) }
        }
    }

    // MARK: The side

    private func sides() {
        func note(_ s: String) -> Widget { Label(s, style: "dim-label").xalign(0).wrap() }
        func page(_ w: [Widget]) -> Widget { ScrolledWindow(Box(.vertical, spacing: 14) { w }.margin(16), horizontal: GTK_POLICY_NEVER) }
        func line(_ n: String, _ w: Widget) -> Widget { Box(.horizontal, spacing: 8) { Label(n).xalign(0).expand(horizontal: true); w } }
        palettes.object.onChange("selected") { [unowned self] in palette = palettes.selected }
        /// The SuperGrafx has two.
        func which() -> Widget {
            let d = DropDown(["First", "Second"]) { [unowned self] in if chip != $0 { chip = $0; settle() } }, l = line("Chip", d)
            whiches.append(d)
            whichLines.append(l)
            return l
        }
        /// Back or on by so much, as far as there's any.
        func steps(_ by: @escaping @MainActor () -> Int, _ most: @escaping @MainActor () -> Int) -> Widget {
            func go(_ icon: String, _ way: Int, _ help: String) -> Button {
                Button(icon: icon) { [unowned self] in
                    let to = min(max(0, address + by() * way), most())
                    if to != address { address = to; settle() }
                }.tooltip(help)
            }
            return Box(.horizontal) { go("list-remove-symbolic", -1, "Back"); go("list-add-symbolic", 1, "On") }.linked()
        }
        right.add(page([which(), facts.box, CheckButton("Show what’s on the screen", isOn: true) { [unowned self] in frame = $0; picture.area.queueDraw() }, ChipsWindow.layers(),
                        note("The yellow frame’s where it’s scrolled to now. A program can move it on the way down, and many do.")]), name: "Map")
        let row = { [unowned self] in tab == .tiles ? 0x200 : 0x400 }
        right.add(page([which(), line("From", from), line("A page", steps({ 0x1000 }, { 0x7000 })), line("A row", steps(row, { 0x8000 - row() })), line("Palette", palettes), tilesNote]), name: "Tiles")
        let s = { [unowned self] (n: Int) in info.sprites.indices.contains(n) ? info.sprites[n] : Sprite(id: 0, x: 0, y: 0, width: 0, height: 0, address: 0, palette: 0, front: false, flips: "", visible: false) }
        sprites.column("", width: 34) { "\(s($0).id)" }
        sprites.column("Where", width: 84) { "\(s($0).x), \(s($0).y)" + (s($0).visible ? "" : " –") }
        sprites.column("Size", width: 56) { "\(s($0).width)×\(s($0).height)" }
        sprites.column("At", width: 64, monospace: true) { String(format: "$%04X", s($0).address) }
        sprites.column("Pal", width: 40) { "\(s($0).palette)" }
        sprites.column("", expand: true) { s($0).flips }
        sprites.onSelectionChanged { [unowned self] in if let n = $0.first { selected = n; picture.area.queueDraw() } }
        right.add(ScrolledWindow(sprites), name: "Sprites")
        GObjectRef(picker).onChange("rgba") { [unowned self] in
            guard !settingColour, let c = gtk_color_dialog_button_get_rgba(cast(picker))?.pointee else { return }
            let v = [c.blue, c.red, c.green].enumerated().reduce(0) { $0 | Int(($1.element * 7).rounded()) << ($1.offset * 3) }
            m.debugger.run("poke", ["space": "palette", "address": chosen * 2, "value": v, "size": 2])
        }
        right.add(page([one, colourFacts.box, Widget(cast(picker) as WidgetPointer).tooltip("Change it"), colourNote]), name: "Colours")
    }
}
