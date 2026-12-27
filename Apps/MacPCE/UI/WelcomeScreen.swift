import SwiftUI

/// The first thing MacPCE shows (unless Settings says otherwise): its
/// three parts, the console, the Game Library and the debugger, and things
/// worth trying. (After MacBeeb's and MacArch's.)
struct WelcomeScreen: View {
    static let title = "Welcome to MacPCE"
    @AppStorage(LaunchScreen.key, store: AppSettings.store) private var launch = LaunchScreen.preference
    @State private var library = GameLibrary.shared
    @State private var unseen = WhatsNew.unseen

    var body: some View {
        VStack(alignment: .leading, spacing: 26) {
            hero
            HStack(alignment: .top, spacing: 18) { consoleCard; gamesCard; debugCard }
                .fixedSize(horizontal: false, vertical: true)
            explore
            footer
        }
        .padding(.horizontal, 36).padding(.top, 30).padding(.bottom, 22)
        .frame(width: 1060)
        .background(HomeBackground())
        .preferredColorScheme(.light)
        .dropDestination(for: URL.self) { urls, _ in
            guard let u = urls.first(where: Machine.canOpen) else { return false }
            go { Machine.shared.open(u) }
            return true
        }
    }

    private func go(_ action: () -> Void) {
        action()
        Windows.dismiss?(id: Windows.ID.welcome.rawValue)
    }

    // MARK: Hero

    private var hero: some View {
        HStack(alignment: .center, spacing: 32) {
            VStack(alignment: .leading, spacing: 12) {
                Text("Welcome to").font(.title2.weight(.medium)).foregroundStyle(.secondary)
                Text("MacPCE")
                    .font(.system(size: 64, weight: .heavy, design: .rounded))
                    .foregroundStyle(LinearGradient(colors: [Theme.orange, Theme.red], startPoint: .top, endPoint: .bottom))
                Text("The PC Engine, or the TurboGrafx-16, on your Mac. Put a HuCard or a disc in and play, look through your library, or take the whole machine apart while it runs.")
                    .font(.title3).foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: 470, alignment: .leading)
                ButtonRow().padding(.top, 4)
            }
            Spacer(minLength: 0)
            KiteDayScreen().frame(width: 400, height: 250)
        }
    }

    // MARK: The three parts

    private var consoleCard: some View {
        WelcomeCard(colour: Theme.orange, symbol: "gamecontroller", title: "The Console",
                    blurb: "With the SuperGrafx’s second video chip and the CD-ROM²’s drive, whenever a game wants them. Plug in some controllers, up to five, or play from the keyboard. Rewind when it goes wrong.") {
            CardArt()
        } actions: {
            if let g = library.recent.first {
                Button { go { Machine.shared.open(g.url, resume: Machine.shared.hasResume(g.url)) } } label: {
                    Label("Continue \(g.title)", systemImage: "play.fill").lineLimit(1).frame(maxWidth: .infinity)
                }
                .buttonStyle(.bordered).controlSize(.large)
                .help("Pick up where you left off")
            }
            Button { if let u = Included.all[0].url { go { Machine.shared.open(u) } } } label: { Label("Try a Demo", systemImage: "sparkles.tv").frame(maxWidth: .infinity) }
                .buttonStyle(.bordered).controlSize(.large)
                .help("One of the programs that come with MacPCE")
            Button { let m = Machine.shared; m.openGame(); if m.isOn { go {} } } label: { Label("Open a Game…", systemImage: "square.and.arrow.down").frame(maxWidth: .infinity) }
                .buttonStyle(.borderedProminent).tint(Theme.orange).controlSize(.large)
                .help("A HuCard: PCE, SGX or BIN, zipped or not. A disc: CUE, CHD or ISO. Or HuC6280 source")
        }
    }

    private var gamesCard: some View {
        WelcomeCard(colour: Theme.red, symbol: "books.vertical", title: "Game Library",
                    blurb: "Drag in your HuCards and discs, or a whole folder of them, and they’re sorted, named and ready. With the PC Engine Classics, a Top 25 to look out on your shelves.") {
            CoverFan()
        } actions: {
            Button { go { Windows.open(.library) } } label: { Label("Browse Games", systemImage: "gamecontroller").frame(maxWidth: .infinity) }
                .buttonStyle(.borderedProminent).tint(Theme.red).controlSize(.large)
        }
    }

    private var debugCard: some View {
        WelcomeCard(colour: Theme.amber, symbol: "ladybug", title: "The Debugger",
                    blurb: "Step forwards, or backwards. Watch memory, look inside video memory, silence a voice, hide the sprites, patch code as it runs, and see which routine is eating the frame.") {
            CodeArt()
        } actions: {
            Button { go { Windows.open(.console); Windows.open(.video) } } label: { Label("Look at Video Memory", systemImage: "square.grid.3x3.square").frame(maxWidth: .infinity) }
                .buttonStyle(.bordered).controlSize(.large)
            Button { go { Windows.open(.console); Windows.open(.debugger) } } label: { Label("Open the Debugger", systemImage: "hammer").frame(maxWidth: .infinity) }
                .buttonStyle(.borderedProminent).tint(Color(red: 0.82, green: 0.45, blue: 0.05)).controlSize(.large)
        }
    }

    // MARK: Explore

    private var explore: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Things to Try").font(.headline).foregroundStyle(.secondary)
            HStack(spacing: 12) {
                ExploreTile(symbol: "brain", colour: Theme.red, title: "Let an AI drive", detail: "Connect an agent with MCP") { Windows.open(.agentSetup) }
                ExploreTile(symbol: "mountain.2", colour: Theme.amber, title: "See the lake", detail: "Every line on its own") { if let u = Included.all[1].url { go { Machine.shared.open(u) } } }
                ExploreTile(symbol: "hammer", colour: Theme.orange, title: "Write something", detail: "Open its source, and it runs") {
                    if let u = Included.all[2].url { go { Machine.shared.open(u); Windows.open(.debugger) } }
                }
                ExploreTile(symbol: "gift", colour: Theme.orange, title: "What’s new in \(WhatsNew.version)", detail: "Everything in this version", badge: unseen ? "New" : nil) {
                    unseen = false
                    Windows.open(.whatsNew)
                }
            }
        }
    }

    private var footer: some View {
        HStack(spacing: 10) {
            Text("When MacPCE opens, show").foregroundStyle(.secondary)
            Picker("When MacPCE opens, show", selection: $launch) { ForEach(LaunchScreen.allCases) { Text($0.title).tag($0) } }.labelsHidden().fixedSize()
            Spacer()
            Text("Window ▸ Welcome to MacPCE brings this back.").font(.callout).foregroundStyle(.tertiary)
        }
    }
}

// MARK: - Pieces

private struct WelcomeCard<Art: View, Actions: View>: View {
    let colour: Color
    let symbol: String
    var fallback: String?
    let title: String
    let blurb: String
    @ViewBuilder var art: Art
    @ViewBuilder var actions: Actions
    @State private var hovering = false

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            art.frame(height: 132).frame(maxWidth: .infinity).clipShape(RoundedRectangle(cornerRadius: 12))
            HStack(spacing: 8) {
                Image(systemName: NSImage(systemSymbolName: symbol, accessibilityDescription: nil) == nil ? fallback ?? "square" : symbol).foregroundStyle(colour)
                Text(title).font(.title2.weight(.bold))
            }
            Text(blurb).font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            VStack(spacing: 8) { actions }
        }
        .padding(16)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background { RoundedRectangle(cornerRadius: 18).fill(.white.opacity(hovering ? 1 : 0.8)) }
        .overlay {
            RoundedRectangle(cornerRadius: 18)
                .strokeBorder(LinearGradient(colors: [colour.opacity(hovering ? 0.9 : 0.4), Theme.ink.opacity(0.08)], startPoint: .top, endPoint: .bottom), lineWidth: 1.5)
        }
        .shadow(color: Theme.ink.opacity(hovering ? 0.22 : 0.08), radius: hovering ? 22 : 10, y: 4)
        .scaleEffect(hovering ? 1.012 : 1)
        .animation(.snappy(duration: 0.2), value: hovering)
        .onHover { hovering = $0 }
    }
}

private struct ExploreTile: View {
    let symbol: String, colour: Color, title: String, detail: String
    var badge: String?
    let action: () -> Void
    @State private var hovering = false

    var body: some View {
        Button(action: action) {
            HStack(spacing: 12) {
                Image(systemName: symbol).font(.title2).foregroundStyle(colour).frame(width: 30)
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).font(.callout.weight(.semibold)).lineLimit(1)
                    Text(detail).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                }
                Spacer(minLength: 0)
                if let badge { Text(badge).font(.caption.weight(.bold)).padding(.horizontal, 7).padding(.vertical, 3).foregroundStyle(.white).background(colour, in: Capsule()) }
            }
            .padding(12)
            .frame(maxWidth: .infinity)
            .background(.white.opacity(hovering ? 1 : 0.7), in: RoundedRectangle(cornerRadius: 12))
            .overlay { RoundedRectangle(cornerRadius: 12).strokeBorder(hovering ? colour.opacity(0.7) : Theme.ink.opacity(0.08), lineWidth: 1.5) }
            .contentShape(RoundedRectangle(cornerRadius: 12))
        }
        .buttonStyle(.plain)
        .onHover { hovering = $0 }
        .animation(.snappy(duration: 0.15), value: hovering)
    }
}

private struct HomeBackground: View {
    var body: some View {
        ZStack {
            Theme.paper
            RadialGradient(colors: [Theme.amber.opacity(0.3), .clear], center: UnitPoint(x: 0.95, y: 0), startRadius: 0, endRadius: 620)
            RadialGradient(colors: [Theme.orange.opacity(0.12), .clear], center: UnitPoint(x: 0, y: 1), startRadius: 0, endRadius: 600)
        }
        .ignoresSafeArea()
    }
}

/// The pad's buttons, from the left: Select and Run, and then II and I.
struct ButtonRow: View {
    var size = 20.0
    var body: some View {
        HStack(spacing: size * 0.5) {
            ForEach(["SELECT", "RUN"], id: \.self) { l in
                VStack(spacing: size * 0.16) {
                    Capsule().fill(LinearGradient(colors: [Color(white: 0.42), Color(white: 0.24)], startPoint: .top, endPoint: .bottom)).frame(width: size * 1.7, height: size * 0.62)
                    Text(l).font(.system(size: size * 0.38, weight: .bold, design: .rounded)).foregroundStyle(.secondary)
                }.offset(y: size * 0.14)
            }
            ForEach(["II", "I"], id: \.self) { l in
                Circle().fill(RadialGradient(colors: [Theme.orange, Theme.red], center: UnitPoint(x: 0.35, y: 0.25), startRadius: 0, endRadius: size))
                    .frame(width: size * 1.45, height: size * 1.45)
                    .overlay { Circle().strokeBorder(.white.opacity(0.35), lineWidth: size * 0.07) }
                    .overlay { Text(l).font(.system(size: size * 0.66, weight: .heavy, design: .serif)).foregroundStyle(.white) }
                    .shadow(color: Theme.red.opacity(0.35), radius: size * 0.12, y: size * 0.08)
            }
        }
        .accessibilityHidden(true)
    }
}

/// A card, going in, and a disc behind.
private struct CardArt: View {
    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 30)) { c in
            let t = c.date.timeIntervalSinceReferenceDate
            ZStack(alignment: .bottom) {
                LinearGradient(colors: [Theme.amber.opacity(0.55), Theme.orange.opacity(0.35)], startPoint: .topLeading, endPoint: .bottomTrailing)
                disc.rotationEffect(.degrees(t.truncatingRemainder(dividingBy: 8) * 45)).frame(width: 104, height: 104).offset(x: 92, y: -22)
                card.frame(width: 84, height: 100).shadow(color: Theme.ink.opacity(0.35), radius: 7, y: 4).offset(x: -34, y: -18 + 6 * sin(t * 1.3))
                // The console: small, square and white
                UnevenRoundedRectangle(topLeadingRadius: 9, topTrailingRadius: 9).fill(LinearGradient(colors: [.white, Color(white: 0.86)], startPoint: .top, endPoint: .bottom))
                    .overlay(alignment: .top) { HStack { Capsule().fill(Theme.ink.opacity(0.85)).frame(width: 96, height: 5); Spacer(); Capsule().fill(Theme.orange).frame(width: 26, height: 7) }.padding(.horizontal, 24).padding(.top, 9) }
                    .frame(width: 214, height: 42)
                    .shadow(color: Theme.ink.opacity(0.35), radius: 9, y: -1)
            }
        }
        .accessibilityHidden(true)
    }
    private var card: some View {
        RoundedRectangle(cornerRadius: 6).fill(.white)
            .overlay(alignment: .top) {
                RoundedRectangle(cornerRadius: 3).fill(LinearGradient(colors: [Theme.orange, Theme.red], startPoint: .top, endPoint: .bottom)).frame(height: 46).padding(6)
                    .overlay { HStack(alignment: .bottom, spacing: 3) { ForEach(0..<6) { i in Rectangle().fill(.white.opacity(0.85)).frame(width: 6, height: [12.0, 22, 16, 28, 20, 10][i]) } } }
            }
            .overlay(alignment: .bottom) { HStack(spacing: 2.5) { ForEach(0..<13, id: \.self) { _ in Rectangle().fill(Color(red: 0.84, green: 0.66, blue: 0.28)).frame(width: 3, height: 14) } }.padding(.bottom, 4) }
    }
    private var disc: some View {
        ZStack {
            Circle().fill(AngularGradient(colors: [Color(white: 0.95), Theme.amber.opacity(0.6), Color(white: 0.8), .white, Theme.orange.opacity(0.4), Color(white: 0.85), Color(white: 0.95)], center: .center))
            Circle().strokeBorder(Color(white: 0.7), lineWidth: 0.7)
            Circle().fill(Color(white: 0.93)).frame(width: 34, height: 34)
            Circle().fill(Theme.orange.opacity(0.5)).frame(width: 13, height: 13)
        }
    }
}

/// Some covers, fanned out: the user's own, or the Classics'.
private struct CoverFan: View {
    @State private var library = GameLibrary.shared
    var body: some View {
        ZStack {
            LinearGradient(colors: [Theme.red.opacity(0.45), Theme.orange.opacity(0.2)], startPoint: .topLeading, endPoint: .bottomTrailing)
            let mine = library.games.filter { library.cover($0) != nil }.prefix(5)
            ForEach(0..<5) { i in
                let place = Double(i) - 2
                Group {
                    if mine.count >= 5 { CoverView(game: mine[i]) } else { DrawnCover(classic: Classic.all[[6, 3, 1, 2, 17][i]]) }
                }
                .frame(width: 84, height: 84)
                .clipShape(RoundedRectangle(cornerRadius: 5))
                .shadow(color: .black.opacity(0.5), radius: 6, y: 3)
                .rotationEffect(.degrees(place * 9), anchor: .bottom)
                .offset(x: place * 42, y: abs(place) * 7 + 6)
                .zIndex(-abs(place))
            }
        }
        .accessibilityHidden(true)
    }
}

/// Code scrolling past a breakpoint.
private struct CodeArt: View {
    static let code = ["tma     #6", "pha", "lda     #BANK(Moths)", "tam     #6", "tst     #$20, Flags", "jsr     DrawMoths", "st0     #$05", "tia     Sprites, VDC, 512", "bbr3    Held, .still", "inc     FlyX", "sax", "bra     Loop"]
    static let places = [2, 1, 2, 2, 3, 3, 2, 7, 3, 2, 1, 2].reduce(into: [0xE1A4]) { $0.append($0.last! + $1) }
    var body: some View {
        TimelineView(.periodic(from: .now, by: 0.8)) { c in
            let n = Int(c.date.timeIntervalSinceReferenceDate / 0.8)
            ZStack(alignment: .leading) {
                LinearGradient(colors: [Color(red: 0.30, green: 0.17, blue: 0.12), Color(red: 0.16, green: 0.09, blue: 0.07)], startPoint: .topLeading, endPoint: .bottomTrailing)
                VStack(alignment: .leading, spacing: 2) {
                    ForEach(0..<7) { row in
                        let i = (n + row) % Self.code.count
                        HStack(spacing: 8) {
                            Circle().fill(i == 4 ? Theme.red : .clear).frame(width: 8, height: 8)
                            Text(String(format: "00:%04X", Self.places[i])).foregroundStyle(.white.opacity(0.35))
                            Text(Self.code[i]).foregroundStyle(row == 3 ? Color.black : .white.opacity(0.85)).lineLimit(1)
                            Spacer(minLength: 0)
                        }
                        .padding(.horizontal, 12)
                        .background(row == 3 ? Theme.amber : .clear)
                    }
                }
                .font(.system(size: 11.5, weight: .medium, design: .monospaced))
            }
        }
        .accessibilityHidden(true)
    }
}

/// What the console was good at: big bright sprites, and a sky with a
/// different colour on every line.
struct KiteDayScreen: View {
    private static let across = 100
    private static func hills(_ x: Int, _ a: Double, _ b: Double, _ tall: Double) -> Double { (sin(Double(x) * a) + sin(Double(x) * b + 1.7) * 0.6 + 1.6) / 3.2 * tall }

    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 30)) { c in
            let t = c.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 3600)
            Canvas { g, size in
                let across = Self.across, px = size.width / Double(across), down = Int(size.height / px) + 1
                func dot(_ x: Int, _ y: Int, _ w: Int, _ h: Int, _ c: Color) { g.fill(Path(CGRect(x: Double(x) * px, y: Double(y) * px, width: Double(w) * px + 0.5, height: Double(h) * px + 0.5)), with: .color(c)) }
                // Morning: from blue-green down to apricot, two lines to a colour.
                for y in stride(from: 0, to: down, by: 2) {
                    let f = Double(y) / Double(down)
                    dot(0, y, across, 2, Color(red: 0.36 + f * 0.66, green: 0.72 + f * 0.12, blue: 0.80 - f * 0.28))
                }
                let sun = (x: 76, y: down / 2 - 6, r: 9)
                for y in -sun.r...sun.r { let w = Int(Double(sun.r * sun.r - y * y).squareRoot() + 0.5); dot(sun.x - w, sun.y + y, w * 2, 1, Color(red: 1, green: 0.95 - Double(y + sun.r) * 0.012, blue: 0.75 - Double(y + sun.r) * 0.02)) }
                // Clouds, each with a flat bottom
                for (i, cloud) in [(10, 8, 14), (52, 15, 18), (90, 5, 11), (128, 12, 15)].enumerated() {
                    let x = (cloud.0 + 400 - Int(t * (2 + Double(i % 2)))) % 150 - 25
                    for r in 0..<4 { dot(x + (3 - r) * 2 - r % 2, cloud.1 + r, cloud.2 - (3 - r) * 4 + r, 1, .white.opacity(r == 3 ? 0.65 : 0.95)) }
                }
                // Hills, the near ones faster and warmer.
                for (speed, a, b, tall, base, colour) in [(3.0, 0.09, 0.21, 14.0, 13, Color(red: 0.93, green: 0.68, blue: 0.52)), (7, 0.13, 0.31, 11, 7, Color(red: 0.86, green: 0.43, blue: 0.29)), (15, 0.19, 0.44, 6, 2, Color(red: 0.55, green: 0.18, blue: 0.16))] {
                    for x in 0..<across {
                        let n = x + Int(t * speed), h = Int(Self.hills(n, a, b, tall)) + base
                        dot(x, down - h, 1, h, colour)
                        if (n * 7) % 5 < 2 { dot(x, down - h, 1, 1, .white.opacity(0.22)) }
                    }
                }
                // Two kites, each with a tail that follows.
                for (kx, ky, main, other, phase) in [(24, 17, Theme.orange, Color.white, 0.0), (56, 26, Color(red: 0.16, green: 0.42, blue: 0.62), Theme.amber, 2.1)] {
                    let x = kx + Int(sin(t * 0.8 + phase) * 6), y = ky + Int(sin(t * 1.3 + phase) * 4)
                    for r in -8...8 {
                        let w = r < 0 ? 8 + r : 8 - (r * 8 / 9)
                        dot(x - w, y + r, w, 1, r < 0 ? main : other)
                        dot(x, y + r, w, 1, r < 0 ? other : main)
                    }
                    for i in 0..<12 {
                        let tx = x - i * 2 - 1 + Int(sin(t * 3 + phase - Double(i) * 0.55) * 2), ty = y + 9 + i / 2 + Int(sin(t * 4 + phase - Double(i) * 0.7) * 2)
                        dot(tx, ty, 2, 1, Theme.ink.opacity(0.6))
                        if i % 3 == 2 { dot(tx - 1, ty - 1, 3, 3, i % 2 == 0 ? main : other) }
                    }
                }
                var y = 0.0
                while y < size.height { g.fill(Path(CGRect(x: 0, y: y, width: size.width, height: 1)), with: .color(.black.opacity(0.09))); y += 3 }
            }
        }
        .clipShape(RoundedRectangle(cornerRadius: 14))
        .overlay { RoundedRectangle(cornerRadius: 14).strokeBorder(Theme.ink.opacity(0.18), lineWidth: 1) }
        .padding(11)
        .background(RoundedRectangle(cornerRadius: 22).fill(LinearGradient(colors: [.white, Color(white: 0.88)], startPoint: .top, endPoint: .bottom)).shadow(color: Theme.ink.opacity(0.3), radius: 18, y: 8))
        .accessibilityElement()
        .accessibilityLabel("Two kites over the hills on a bright morning")
    }
}

/// What MacPCE shows when it opens.
enum LaunchScreen: String, CaseIterable, Identifiable {
    case welcome, console, library
    var id: String { rawValue }
    static let key = "launchScreen"
    var title: String {
        switch self {
        case .welcome: "The Welcome Screen"
        case .console: "The Console"
        case .library: "The Game Library"
        }
    }
    static var preference: LaunchScreen { AppSettings.store.string(forKey: key).flatMap(LaunchScreen.init) ?? .welcome }
    nonisolated static let atLaunch: LaunchScreen = AppSettings.store.string(forKey: key).flatMap(LaunchScreen.init) ?? .welcome
}

/// With the welcome screen as the opening screen, MacPCE's a place to
/// come back to: closing the last other window brings it back, and closing
/// that quits.
@MainActor
enum WelcomeReturn {
    static func start() {
        NotificationCenter.default.addObserver(forName: NSWindow.willCloseNotification, object: nil, queue: .main) { note in
            let title = (note.object as? NSWindow)?.title
            MainActor.assumeIsolated {
                guard LaunchScreen.preference == .welcome, !AppSettings.isSelfTest else { return }
                Task { @MainActor in
                    try? await Task.sleep(for: .milliseconds(400))
                    guard !NSApp.windows.contains(where: { $0.isVisible && !($0 is NSPanel) && $0.styleMask.contains(.titled) }) else { return }
                    if title == WelcomeScreen.title { NSApp.terminate(nil) } else { Windows.open(.welcome) }
                }
            }
        }
    }
}
