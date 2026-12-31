import Foundation

/// MacPCE's Top 25: what to look out on your shelves. It's a guide, not
/// a shop: each lights up when your own copy of it is in the library.
struct Classic: Identifiable, Hashable {
    let rank: Int
    let title: String
    let year: Int
    let developer: String
    let genre: String
    let blurb: String
    /// What else it's been called: elsewhere, or by whoever named the file.
    var also: [String] = []
    let hue: Double
    var pad = "a two-button pad"
    /// What else it takes
    var needs = ""
    var id: Int { rank }

    private static func plain(_ s: String) -> String { s.lowercased().replacingOccurrences(of: "&", with: "and").filter { $0.isLetter || $0.isNumber } }
    private static let byName: [String: Classic] = Dictionary(all.flatMap { c in ([c.title] + c.also).map { (plain($0), c) } }, uniquingKeysWith: { a, _ in a })

    /// By a file's name
    static func matching(title: String) -> Classic? { byName[plain(title)] }

    static let all: [Classic] = [
        .init(rank: 1, title: "Castlevania: Rondo of Blood", year: 1993, developer: "Konami", genre: "Action", blurb: "Richter Belmont, a whip, and the best-dressed castle on the console. There are ways through it you won’t find the first time. Only sold in Japan.", also: ["Akumajou Dracula X - Chi no Rondo", "Akumajou Dracula X: Chi no Rondo", "Dracula X", "Castlevania - Rondo of Blood", "Rondo of Blood"], hue: 0.99, needs: "a Super CD-ROM² System Card"),
        .init(rank: 2, title: "Ys Book I & II", year: 1989, developer: "Alfa System", genre: "Role-playing", blurb: "Two adventures on one disc, with people who talk and a soundtrack that sold the drive. You fight by running into things, and it works.", also: ["Ys I & II", "Ys Books I & II", "Ys I-II"], hue: 0.58, needs: "a CD-ROM² System Card"),
        .init(rank: 3, title: "Bonk’s Adventure", year: 1989, developer: "Red Company and Atlus", genre: "Platform", blurb: "A bald caveman who does everything with his head: enemies, walls, and climbing with his teeth. PC Genjin in Japan, and it’s a pun.", also: ["Bonk's Adventure", "PC Genjin", "PC Genjin - Pithecanthropus Computerurus", "BC Kid"], hue: 0.08),
        .init(rank: 4, title: "Blazing Lazers", year: 1989, developer: "Compile", genre: "Shooter", blurb: "Fast, generous, and always giving you something bigger to fire. Gunhed in Japan, after a film nobody remembers half as well.", also: ["Gunhed", "GunHed - Blazing Lazers"], hue: 0.62),
        .init(rank: 5, title: "R-Type", year: 1988, developer: "Irem and Hudson Soft", genre: "Shooter", blurb: "The arcade game, very nearly whole, a few months after the console came out. In Japan it took two cards to hold it.", also: ["R-Type I", "R-Type Part-1", "R-Type Complete CD"], hue: 0.54),
        .init(rank: 6, title: "Soldier Blade", year: 1992, developer: "Hudson Soft", genre: "Shooter", blurb: "The last of the Star Soldiers and the smoothest. Throw your spare weapon at things, and mind the train.", hue: 0.02),
        .init(rank: 7, title: "Devil’s Crush", year: 1990, developer: "Compile", genre: "Pinball", blurb: "Pinball in a cathedral, with skulls, monks and a lady who isn’t quite herself. There’s no better table with no legs. Devil Crash in Japan.", also: ["Devil's Crush", "Devil Crash", "Devil Crash - Naxat Pinball"], hue: 0.78),
        .init(rank: 8, title: "Gate of Thunder", year: 1992, developer: "Hudson Soft", genre: "Shooter", blurb: "Heavy metal off the disc, and hardly a frame to spare. It came with the console, for some lucky people.", hue: 0.05, needs: "a Super CD-ROM² System Card"),
        .init(rank: 9, title: "Bomberman ’94", year: 1993, developer: "Hudson Soft", genre: "Action", blurb: "Mazes, bombs, and a kangaroo to ride. For five round one television, which is what multitaps were invented for.", also: ["Bomberman '94", "Bomberman 94", "Bomber Man '94"], hue: 0.55, pad: "as many pads as you’ve friends"),
        .init(rank: 10, title: "Lords of Thunder", year: 1993, developer: "Hudson Soft", genre: "Shooter", blurb: "Choose your armour, choose your land, and try to hear yourself think over the guitars. Winds of Thunder in Japan.", also: ["Winds of Thunder"], hue: 0.13, needs: "a Super CD-ROM² System Card"),
        .init(rank: 11, title: "Military Madness", year: 1989, developer: "Hudson Soft", genre: "Strategy", blurb: "A war on the Moon, in hexagons. Everything that came after borrowed something from it. Nectaris in Japan.", also: ["Nectaris"], hue: 0.35),
        .init(rank: 12, title: "Neutopia", year: 1989, developer: "Hudson Soft", genre: "Action adventure", blurb: "A sword, a shield, eight medallions and a great many caves. It knows exactly which game it wants to be, and is very good at it.", also: ["Neutopia (USA)"], hue: 0.30),
        .init(rank: 13, title: "Legendary Axe", year: 1988, developer: "Aicom", genre: "Action", blurb: "Wait for your strength to build up, then swing. It was in the shops the day the TurboGrafx was. Makyou Densetsu in Japan.", also: ["The Legendary Axe", "Makyou Densetsu", "Makyou Densetsu - The Legendary Axe"], hue: 0.10),
        .init(rank: 14, title: "Dungeon Explorer", year: 1989, developer: "Atlus", genre: "Action role-playing", blurb: "Pick who you’d like to be from eight, bring four friends, and go down the stairs.", hue: 0.72, pad: "up to five pads"),
        .init(rank: 15, title: "Super Star Soldier", year: 1990, developer: "Kaneko", genre: "Shooter", blurb: "Eight stages, four weapons, and two and five-minute modes for seeing who’s really good at it.", hue: 0.60),
        .init(rank: 16, title: "Splatterhouse", year: 1990, developer: "Namco", genre: "Beat ’em up", blurb: "A nasty house, a plank of wood, and a mask that’s doing you no good at all. Not for the little ones.", hue: 0.97),
        .init(rank: 17, title: "Alien Crush", year: 1988, developer: "Compile", genre: "Pinball", blurb: "Two screens of pinball inside something that’s alive. The bumpers blink at you.", hue: 0.33),
        .init(rank: 18, title: "Ninja Spirit", year: 1990, developer: "Irem", genre: "Action", blurb: "A white-haired ninja, four weapons, and shadows that do whatever you did. Saigo no Nindou in Japan.", also: ["Saigo no Nindou", "Saigo no Nindou - Ninja Spirit"], hue: 0.48),
        .init(rank: 19, title: "Magical Chase", year: 1991, developer: "Quest", genre: "Shooter", blurb: "A witch with two star-shaped friends, and a pumpkin who sells things. Sweet, clever, and nowadays ruinous to buy.", hue: 0.85),
        .init(rank: 20, title: "Air Zonk", year: 1992, developer: "Red Company", genre: "Shooter", blurb: "Bonk’s great-great-something, in sunglasses. Rescue a friend and you turn into something odder still. PC Denjin in Japan.", also: ["PC Denjin", "PC Denjin - Punkic Cyborgs"], hue: 0.16),
        .init(rank: 21, title: "Snatcher", year: 1992, developer: "Konami", genre: "Adventure", blurb: "Robots are replacing people, and you’re the detective. A film noir with a laser pistol. It’s in Japanese.", also: ["Snatcher CD-ROMantic", "Snatcher - CD-ROMantic"], hue: 0.64, needs: "a Super CD-ROM² System Card"),
        .init(rank: 22, title: "Street Fighter II: Champion Edition", year: 1993, developer: "Capcom", genre: "Fighting", blurb: "Twenty megabits, on a card so big it needed a trick to be read at all. All twelve fighters, and six buttons to do it with.", also: ["Street Fighter II'", "Street Fighter II' - Champion Edition", "Street Fighter II - Champion Edition", "Street Fighter II Dash - Champion Edition", "Street Fighter II Champion Edition"], hue: 0.03, pad: "two six-button pads"),
        .init(rank: 23, title: "Ghouls ’n Ghosts", year: 1990, developer: "NEC Avenue", genre: "Action", blurb: "The SuperGrafx’s best excuse: rain, wind and guillotines on two backgrounds, and a knight in his underwear. Daimakaimura in Japan.", also: ["Daimakaimura", "Dai Makaimura", "Ghouls'n Ghosts", "Ghouls 'n Ghosts"], hue: 0.75, needs: "a SuperGrafx"),
        .init(rank: 24, title: "Galaga ’90", year: 1988, developer: "Namco", genre: "Shooter", blurb: "They dance before they attack. Lose a ship on purpose, win it back, and have two; or three. Galaga ’88 in Japan.", also: ["Galaga '90", "Galaga '88", "Galaga 88", "Galaga 90"], hue: 0.67),
        .init(rank: 25, title: "Sapphire", year: 1995, developer: "CAProduction", genre: "Shooter", blurb: "The one everyone shows people: great turning things that look solid, from a console with no way to make them. Ginga Fukei Densetsu Sapphire, in full.", also: ["Ginga Fukei Densetsu Sapphire", "Ginga Fukei Densetsu - Sapphire"], hue: 0.57, pad: "two pads", needs: "a Super CD-ROM² System Card and an Arcade Card"),
    ]
}

/// A program that comes with MacPCE.
struct Included: Identifiable {
    let file: String, title: String, detail: String, about: String, hue: Double
    var id: String { file }
    var url: URL? { AppSettings.resource("programs/\(file)") }
    static let all: [Included] = [
        .init(file: "Hello.asm", title: "Hello", detail: "Demo · HuC6280", about: "Big letters made of sprites, a bouncing ball, a background sliding away underneath, and a tune on the console’s six voices.", hue: 0.04),
        .init(file: "Lake.asm", title: "Lake", detail: "Demo · Every line on its own", about: "Four ranges of hills and their reflections, from one background: the video chip’s told something new on every line. The D-pad goes faster and slower.", hue: 0.88),
        .init(file: "Firefly.asm", title: "Firefly", detail: "Game · HuC6280", about: "A firefly, a great many moths, and their queen. Run begins, and I or II throws sparks. The best score’s kept in backup memory.", hue: 0.24),
    ]
}
