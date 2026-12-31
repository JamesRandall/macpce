import PceKit
import CGtk
import Foundation

/// The first thing MacPCE shows (unless Preferences says otherwise): its
/// three parts, the console, the Game Library and the debugger, and things
/// worth trying.
@MainActor
enum WelcomeWindow {
    private static var m: Machine { .shared }
    private static func go(_ run: () -> Void) { run(); Windows.dismiss(.welcome) }
    private static func play(_ n: Int) { if let u = Included.all[n].url { m.open(u) } }

    static func make() -> Window {
        let hero = Box(.horizontal, spacing: 32) {
            Box(.vertical, spacing: 12) {
                Label("Welcome to", style: "title-2", "dim-label").xalign(0)
                name().style("hero").xalign(0)
                Label("The PC Engine, or the TurboGrafx-16, on your computer. Put a HuCard or a disc in and play, look through your library, or take the whole machine apart while it runs.", style: "title-4", "dim-label").xalign(0).wrap().maxWidthChars(48)
                ButtonsArt.make(20).align(horizontal: GTK_ALIGN_START)
            }.expand(horizontal: true).align(vertical: GTK_ALIGN_CENTER)
            KiteDay.make().align(vertical: GTK_ALIGN_CENTER)
        }
        let cards = Box(.horizontal, spacing: 18) {
            card("first", "The Console", "With the SuperGrafx’s second video chip and the CD-ROM²’s drive, whenever a game wants them. Plug in some controllers, up to five, or play from the keyboard. Rewind when it goes wrong.", Art.card()) {
                if let g = GameLibrary.shared.recent.first { Button("Continue \(g.title)") { go { m.open(g.url, resume: m.hasResume(g.url)) } }.tooltip("Pick up where you left off") }
                Button("Try a Demo") { go { play(0) } }.tooltip("One of the programs that come with \(App.name)")
                Button("Open a Game…") { m.openGame() }.style("first").tooltip("A HuCard: PCE, SGX or BIN, zipped or not. A disc: CUE, CHD or ISO. Or HuC6280 source")
            }
            card("second", "Game Library", "Drag in your HuCards and discs, or a whole folder of them, and they’re sorted, named and ready. With the PC Engine Classics, a Top 25 to look out on your shelves.", Art.covers()) {
                Button("Browse Games") { go { Windows.open(.library) } }.style("second")
            }
            card("third", "The Debugger", "Step forwards, or backwards. Watch memory, look inside video memory, silence a voice, hide the sprites, patch code as it runs, and see which routine is eating the frame.", Art.code()) {
                Button("Look at Video Memory") { go { Windows.open(.console); Windows.open(.video) } }
                Button("Open the Debugger") { go { Windows.open(.console); Windows.open(.debugger) } }.style("third")
            }
        }.homogeneous()
        let explore = Box(.horizontal, spacing: 12) {
            tile("network-server-symbolic", "red", "Let an AI drive", "Connect an agent with MCP") { Windows.open(.agentSetup) }
            tile("emoji-nature-symbolic", "amber", "See the lake", "Every line on its own") { go { play(1) } }
            tile("applications-engineering-symbolic", "orange", "Write something", "Open its source, and it runs") { go { play(2); Windows.open(.debugger) } }
            tile("starred-symbolic", "orange", "What’s new in \(WhatsNew.version)", "Everything in this version", new: WhatsNew.unseen) { Windows.open(.whatsNew) }
        }.homogeneous()
        let all = LaunchScreen.allCases
        let launch = DropDown(all.map(\.title), selected: all.firstIndex(of: LaunchScreen.preference) ?? 0) { AppSettings.store.set(all[$0].rawValue, forKey: LaunchScreen.key) }
        let footer = Box(.horizontal, spacing: 10) {
            Label("When \(App.name) opens, show", style: "dim-label")
            launch
            Spacer()
            Label("Menu ▸ Welcome to \(App.name) brings this back.", style: "dim-label")
        }
        let body = Box(.vertical, spacing: 24) { hero; cards; Label("Things to Try", style: "heading", "dim-label").xalign(0); explore; footer }.margin(top: 0, bottom: 22, start: 36, end: 36)
        let w = toolWindow("Welcome to \(App.name)", 1080, 960, header: HeaderBar(title: Label("")), ScrolledWindow(body, horizontal: GTK_POLICY_NEVER).expand())
        w.style("home")
        // (It's light whatever the rest of the desktop is.)
        w.minimumSize(width: 900, height: 480)
        body.onDropFiles { u, _, _ in
            guard let f = u.first(where: Machine.canOpen) else { return false }
            go { m.open(f) }
            return true
        }
        // A game chosen from here has gone in.
        let before = m.consoles
        w.track { if m.consoles != before { MainLoop.after(0) { w.close() } } }
        return w
    }

    /// Its name, from orange to red.
    private static func name() -> Label {
        let last = Double(App.name.count - 1), (a, b) = (Look.orange, Look.red)
        return Label(markup: App.name.enumerated().map { n, c in
            let v = [(a.r, b.r), (a.g, b.g), (a.b, b.b)].map { Int(($0.0 + ($0.1 - $0.0) * Double(n) / last) * 255) }
            return String(format: "<span color=\"#%02X%02X%02X\">", v[0], v[1], v[2]) + "\(c)</span>"
        }.joined())
    }
    private static func card(_ style: String, _ title: String, _ blurb: String, _ art: Widget, @WidgetList _ actions: () -> [Widget]) -> Widget {
        Box(.vertical, spacing: 12) {
            art.size(height: 132)
            Label(title, style: "title-2").xalign(0)
            Label(blurb, style: "dim-label").xalign(0).wrap().align(vertical: GTK_ALIGN_START).expand(vertical: true)
            Box(.vertical, spacing: 8, actions)
        }.style("home-card", style)
    }
    private static func tile(_ icon: String, _ colour: String, _ title: String, _ detail: String, new: Bool = false, _ run: @escaping () -> Void) -> Widget {
        Button(child: Box(.horizontal, spacing: 12) {
            Icon(icon, size: 22).style(colour)
            Box(.vertical, spacing: 2) { Label(title, style: "heading").xalign(0).ellipsize(); Label(detail, style: "caption", "dim-label").xalign(0).ellipsize() }.expand(horizontal: true)
            if new { Label("New", style: "new").align(vertical: GTK_ALIGN_CENTER) }
        }, run).style("explore")
    }
}

/// Something that moves, drawn so many times a second while it can be seen.
@MainActor
func moving(_ width: Int32, _ height: Int32, _ perSecond: Double, _ draw: @escaping @MainActor (Cairo, Double, Double, Double) -> Void) -> DrawingArea {
    let from = Date.now.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 3600), started = CACurrentMediaTime()
    let d = DrawingArea(width: width, height: height) { c, w, h in draw(c, w, h, from + CACurrentMediaTime() - started) }
    var last = 0.0
    d.onTick { _ in
        let t = CACurrentMediaTime()
        if t - last >= 1 / perSecond - 0.004 { last = t; d.queueDraw() }
        return true
    }
    return d.canTarget(false)
}

private let orange = Look.orange, red = Look.red, amber = Look.amber, ink = Look.ink
private func grey(_ v: Double) -> Paint { Paint(v, v, v) }

private extension Cairo {
    /// Fills it with a colour that's lit from somewhere.
    func shine(_ x: Double, _ y: Double, _ far: Double, _ a: Paint, _ b: Paint) {
        let p = cairo_pattern_create_radial(x, y, 0, x, y, far)
        cairo_pattern_add_color_stop_rgb(p, 0, a.r, a.g, a.b)
        cairo_pattern_add_color_stop_rgb(p, 1, b.r, b.g, b.b)
        cairo_set_source(context, p)
        cairo_fill(context)
        cairo_pattern_destroy(p)
    }
    func disc(_ x: Double, _ y: Double, _ r: Double, _ p: Paint) { paint(p); circle(x, y, radius: r); fill() }
    func box(_ x: Double, _ y: Double, _ w: Double, _ h: Double, _ r: Double, _ p: Paint) { paint(p); roundedRectangle(x, y, w, h, radius: r); fill() }
}

/// The pad's buttons, from the left: Select and Run, and then II and I.
@MainActor
enum ButtonsArt {
    static func make(_ s: Double) -> Widget {
        weak var me: DrawingArea?
        let d = DrawingArea(width: Int32(s * 8), height: Int32(s * 1.9)) { c, _, h in
            guard let me else { return }
            let y = h / 2
            for (i, l) in ["SELECT", "RUN"].enumerated() {
                let x = s * 2.2 * Double(i), font = "Sans Bold \(Int(s * 0.38))px", m = c.measure(l, font: font)
                c.roundedRectangle(x, y - s * 0.44, s * 1.7, s * 0.62, radius: s * 0.31)
                c.shade((0, y - s * 0.44), (0, y + s * 0.18), [(grey(0.42), 1), (grey(0.24), 1)])
                c.foreground(of: me, alpha: 0.6)
                c.text(l, x: x + (s * 1.7 - m.width) / 2, y: y + s * 0.28, font: font)
            }
            for (i, l) in ["II", "I"].enumerated() {
                let x = s * (5.125 + 1.95 * Double(i)), r = s * 0.725, font = "Serif Heavy \(Int(s * 0.66))px", m = c.measure(l, font: font)
                c.circle(x, y, radius: r)
                c.shine(x - r * 0.3, y - r * 0.5, s, orange, red)
                c.color(1, 1, 1, 0.35); c.circle(x, y, radius: r - s * 0.035); c.stroke(width: s * 0.07)
                c.color(1, 1, 1)
                c.text(l, x: x - m.width / 2, y: y - m.height / 2, font: font)
            }
        }
        me = d
        // (What it draws needs it for as long as it's there.)
        d.keep(d)
        return d.align(horizontal: GTK_ALIGN_CENTER).canTarget(false)
    }
}

/// What the console was good at: big bright sprites, and a sky with a
/// different colour on every line.
@MainActor
enum KiteDay {
    private static let across = 100
    private static func hills(_ x: Int, _ a: Double, _ b: Double, _ tall: Double) -> Int { Int((sin(Double(x) * a) + sin(Double(x) * b + 1.7) * 0.6 + 1.6) / 3.2 * tall) }

    static func make() -> Widget {
        moving(400, 250, 30) { c, w, h, t in
            c.roundedRectangle(0, 0, w, h, radius: 22)
            c.shade((0, 0), (0, h), [(grey(1), 1), (grey(0.88), 1)])
            c.save()
            c.roundedRectangle(11, 11, w - 22, h - 22, radius: 14)
            c.clip()
            c.translate(11, 11)
            picture(c, w - 22, h - 22, t)
            c.restore()
            c.paint(ink, 0.18); c.roundedRectangle(11.5, 11.5, w - 23, h - 23, radius: 13.5); c.stroke()
        }.accessibleLabel("Two kites over the hills on a bright morning")
    }

    private static func picture(_ c: Cairo, _ width: Double, _ height: Double, _ t: Double) {
        let px = width / Double(across), down = Int(height / px) + 1, white = grey(1)
        func dot(_ x: Int, _ y: Int, _ w: Int, _ h: Int, _ p: Paint, _ a: Double = 1) { c.paint(p, a); c.rectangle(Double(x) * px, Double(y) * px, Double(w) * px + 0.5, Double(h) * px + 0.5); c.fill() }
        // Morning: from blue-green down to apricot, two lines to a colour.
        for y in stride(from: 0, to: down, by: 2) {
            let f = Double(y) / Double(down)
            dot(0, y, across, 2, Paint(0.36 + f * 0.66, 0.72 + f * 0.12, 0.80 - f * 0.28))
        }
        let sun = (x: 76, y: down / 2 - 6, r: 9)
        for y in -sun.r...sun.r { let w = Int(Double(sun.r * sun.r - y * y).squareRoot() + 0.5); dot(sun.x - w, sun.y + y, w * 2, 1, Paint(1, 0.95 - Double(y + sun.r) * 0.012, 0.75 - Double(y + sun.r) * 0.02)) }
        // Clouds, each with a flat bottom
        for (i, cloud) in [(10, 8, 14), (52, 15, 18), (90, 5, 11), (128, 12, 15)].enumerated() {
            let x = (cloud.0 + 400 - Int(t * (2 + Double(i % 2))) % 150) % 150 - 25
            for r in 0..<4 { dot(x + (3 - r) * 2 - r % 2, cloud.1 + r, cloud.2 - (3 - r) * 4 + r, 1, white, r == 3 ? 0.65 : 0.95) }
        }
        // Hills, the near ones faster and warmer.
        for (speed, a, b, tall, base, colour) in [(3.0, 0.09, 0.21, 14.0, 13, Paint(0.93, 0.68, 0.52)), (7, 0.13, 0.31, 11, 7, Paint(0.86, 0.43, 0.29)), (15, 0.19, 0.44, 6, 2, Paint(0.55, 0.18, 0.16))] {
            for x in 0..<across {
                let n = x + Int(t * speed), h = hills(n, a, b, tall) + base
                dot(x, down - h, 1, h, colour)
                if (n * 7) % 5 < 2 { dot(x, down - h, 1, 1, white, 0.22) }
            }
        }
        // Two kites, each with a tail that follows.
        for (kx, ky, main, other, phase) in [(24, 17, orange, white, 0.0), (56, 26, Paint(0.16, 0.42, 0.62), amber, 2.1)] {
            let x = kx + Int(sin(t * 0.8 + phase) * 6), y = ky + Int(sin(t * 1.3 + phase) * 4)
            for r in -8...8 {
                let w = r < 0 ? 8 + r : 8 - (r * 8 / 9)
                dot(x - w, y + r, w, 1, r < 0 ? main : other)
                dot(x, y + r, w, 1, r < 0 ? other : main)
            }
            for i in 0..<12 {
                let tx = x - i * 2 - 1 + Int(sin(t * 3 + phase - Double(i) * 0.55) * 2), ty = y + 9 + i / 2 + Int(sin(t * 4 + phase - Double(i) * 0.7) * 2)
                dot(tx, ty, 2, 1, ink, 0.6)
                if i % 3 == 2 { dot(tx - 1, ty - 1, 3, 3, i % 2 == 0 ? main : other) }
            }
        }
        c.color(0, 0, 0, 0.09)
        for l in stride(from: 0.0, to: height, by: 3) { c.rectangle(0, l, width, 1) }
        c.fill()
    }
}

@MainActor
private enum Art {
    private static func back(_ c: Cairo, _ w: Double, _ h: Double, _ a: (Paint, Double), _ b: (Paint, Double)) {
        c.roundedRectangle(0, 0, w, h, radius: 12)
        c.clip()
        c.rectangle(0, 0, w, h)
        c.shade((0, 0), (w, h), [a, b])
    }
    /// A card, going in, and a disc behind.
    static func card() -> Widget {
        moving(200, 132, 30) { c, w, h, t in
            back(c, w, h, (amber, 0.55), (orange, 0.35))
            disc(c, w / 2 + 92, h - 74, t.truncatingRemainder(dividingBy: 8) * .pi / 4)
            let x = w / 2 - 76, y = h - 118 + 6 * sin(t * 1.3)
            c.paint(ink, 0.25); c.roundedRectangle(x - 2, y + 2, 88, 102, radius: 8); c.fill()
            c.box(x, y, 84, 100, 6, grey(1))
            c.roundedRectangle(x + 6, y + 6, 72, 46, radius: 3)
            c.shade((0, y + 6), (0, y + 52), [(orange, 1), (red, 1)])
            for (i, up) in [12.0, 22, 16, 28, 20, 10].enumerated() { c.color(1, 1, 1, 0.85); c.rectangle(x + 16.5 + Double(i) * 9, y + 43 - up, 6, up); c.fill() }
            for i in 0..<13 { c.color(0.84, 0.66, 0.28); c.rectangle(x + 7.5 + Double(i) * 5.5, y + 82, 3, 14); c.fill() }
            // The console: small, square and white. (Its foot's out of sight.)
            let left = w / 2 - 107, top = h - 42
            c.paint(ink, 0.2); c.roundedRectangle(left - 2, top - 3, 218, 70, radius: 11); c.fill()
            c.roundedRectangle(left, top, 214, 62, radius: 9)
            c.shade((0, top), (0, h), [(grey(1), 1), (grey(0.86), 1)])
            c.paint(ink, 0.85); c.roundedRectangle(left + 24, top + 10, 96, 5, radius: 2.5); c.fill()
            c.box(left + 164, top + 9, 26, 7, 3.5, orange)
        }
    }
    /// A disc, with its shine going round.
    private static func disc(_ c: Cairo, _ x: Double, _ y: Double, _ turn: Double) {
        func mix(_ p: Paint, _ a: Double) -> Paint { Paint(p.r * a + 0.95 * (1 - a), p.g * a + 0.9 * (1 - a), p.b * a + 0.85 * (1 - a)) }
        let shine = [grey(0.95), mix(amber, 0.6), grey(0.8), grey(1), mix(orange, 0.4), grey(0.85), grey(0.95)], n = 72
        for i in 0..<n {
            let f = Double(i) / Double(n) * 6, a = shine[Int(f)], b = shine[Int(f) + 1], k = f - f.rounded(.down), from = turn + Double(i) / Double(n) * 2 * .pi
            c.paint(Paint(a.r + (b.r - a.r) * k, a.g + (b.g - a.g) * k, a.b + (b.b - a.b) * k))
            c.move(x, y)
            // (A little over the next, so that there's no seam.)
            cairo_arc(c.context, x, y, 52, from, from + 2.2 * .pi / Double(n))
            c.fill()
        }
        c.color(0.7, 0.7, 0.7); c.circle(x, y, radius: 51.6); c.stroke(width: 0.7)
        c.disc(x, y, 17, grey(0.93))
        c.paint(orange, 0.5); c.circle(x, y, radius: 6.5); c.fill()
    }
    /// Some covers, fanned out: the user's own, or the Classics'.
    static func covers() -> Widget {
        let l = GameLibrary.shared, mine = l.games.filter { l.cover($0) != nil }.prefix(5)
        let all: [Cover.What] = mine.count >= 5 ? mine.map { .of($0) } : [6, 3, 1, 2, 17].map { .of(Classic.all[$0]) }
        return DrawingArea(width: 200, height: 132) { c, w, h in
            back(c, w, h, (red, 0.45), (orange, 0.2))
            for i in [0, 4, 1, 3, 2] {
                let place = Double(i) - 2
                c.save()
                c.translate(w / 2 + place * 42, h / 2 + 48 + abs(place) * 7)
                cairo_rotate(c.context, place * 9 * .pi / 180)
                c.translate(-42, -84)
                c.color(0, 0, 0, 0.35); c.roundedRectangle(-2, 0, 88, 88, radius: 7); c.fill()
                c.roundedRectangle(0, 0, 84, 84, radius: 5)
                c.clip()
                Cover.draw(c, all[i], 84, 84)
                c.restore()
            }
        }.canTarget(false)
    }
    /// Code scrolling past a breakpoint.
    private static let lines = ["tma     #6", "pha", "lda     #BANK(Moths)", "tam     #6", "tst     #$20, Flags", "jsr     DrawMoths", "st0     #$05", "tia     Sprites, VDC, 512", "bbr3    Held, .still", "inc     FlyX", "sax", "bra     Loop"]
    private static let places = [2, 1, 2, 2, 3, 3, 2, 7, 3, 2, 1, 2].reduce(into: [0xE1A4]) { $0.append($0.last! + $1) }
    static func code() -> Widget {
        moving(200, 132, 4) { c, w, h, t in
            back(c, w, h, (Paint(0.30, 0.17, 0.12), 1), (Paint(0.16, 0.09, 0.07), 1))
            for row in 0..<7 {
                let i = (Int(t / 0.8) + row) % lines.count, y = h / 2 + (Double(row) - 3.5) * 18, font = "Monospace 12px"
                if row == 3 { c.paint(amber); c.rectangle(0, y, w, 18); c.fill() }
                if i == 4 { c.disc(16, y + 9, 4, red) }
                if row == 3 { c.color(0, 0, 0, 0.5) } else { c.color(1, 1, 1, 0.35) }
                c.text(String(format: "00:%04X", places[i]), x: 28, y: y + 1, font: font)
                if row == 3 { c.color(0, 0, 0) } else { c.color(1, 1, 1, 0.85) }
                c.text(lines[i], x: 88, y: y + 1, font: font)
            }
        }
    }
}
