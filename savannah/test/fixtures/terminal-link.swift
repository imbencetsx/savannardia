// Built with terminal/Link.swift by terminal.test.mjs: what the terminal takes from the browser, and what it doesn't.
import AppKit

enum Agent: CaseIterable { case claude, codex, opencode, agy }
@MainActor final class Screen {
    static let shared = Screen()
    func follow(_ told: Told) {}
}

@main enum Check {
    static func main() {
        var failed = 0
        func expect(_ line: String, _ told: Told?) {
            if Link.read(line) != told { failed += 1; print("wrong: \(line.prefix(80)) -> \(String(describing: Link.read(line)))") }
        }
        expect("size 920 1520 2", .size(920, 1520, scale: 2))
        expect("look 1 2763832", .look(dark: true, color: 0x2A2C38))
        expect("pick 3", .pick(3))
        expect("again", .again)
        expect("unload 0", .unload(0))
        expect("quit 3", .quit(3))
        expect("key 1 1 1 0 97 0 41", .key(action: 1, mods: 1, used: 1, code: 0, plain: 97, composing: false, text: "A"))
        expect("key 0 0 0 36 13 0 -", .key(action: 0, mods: 0, used: 0, code: 36, plain: 13, composing: false, text: nil))
        expect("key 1 0 0 0 0 0 c591", .key(action: 1, mods: 0, used: 0, code: 0, plain: 0, composing: false, text: "ő"))
        expect("mark -", .mark(nil))
        expect("mouse -100 2550 0", .mouse(-100, 2550, mods: 0))

        for line in [
            "", " ", "pick", "pick 4", "pick -1", "pick 1 1", "pick 1; ls", "again 1", "unload", "unload 4", "quit", "quit -1", "quit 1 1", "size 0 0 2", "size 1 1 1e3",
            "size 99999999999999999999 1 1", "run ls", "claude", "paste 6c73", "open https://example.com", "look 2 0",
            "key 1 0 0 0 0 0", "key 3 0 0 0 0 0 41", "key 1 0 0 0 0 0 ls", "key 1 0 0 0 0 0 4", "key 1 0 0 0 0 0 4G",
            "key 1 0 0 0 0 0 6c7300", "key 1 0 0 0 0 0 ff", "key 1 0 0 0 0 0 41 41", "key 1 0 0 9999 0 0 41",
            "mark", "mark 4", "button 1 4 0", "wheel 0 0 99", "PICK 1", "pick\t1", "pick 1 ",
            "mark " + String(repeating: "41", count: Link.longest + 1),
        ] { expect(line, nil) }
        exit(failed == 0 ? 0 : 1)
    }
}
