// All that is said between the browser and the terminal, over two pipes only the
// two of them hold. The browser says how big and what colour the panel is, which
// agent was picked, and what the user pressed there. There is no message that
// carries a command, a file or an address, and none to paste or run something.

import AppKit

enum Told: Equatable {
    /// In pixels, and how many of them a point has.
    case size(Int, Int, scale: Int)
    case look(dark: Bool, color: UInt32)
    case show(Bool)
    case focus(Bool)
    case pick(Int)
    case again
    /// Ends an agent, for its session to go on later, or for good.
    case unload(Int)
    case quit(Int)
    case key(action: Int, mods: Int, used: Int, code: Int, plain: Int, composing: Bool, text: String?)
    /// What an input method is still at.
    case mark(String?)
    /// In hundredths of a point from the top left.
    case mouse(Int, Int, mods: Int)
    case button(down: Bool, button: Int, mods: Int)
    case wheel(Int, Int, how: Int)
}

enum Link {
    /// More than a key ever makes. An input method can make a sentence.
    static let longest = 4096

    /// What a line means. One that isn't exactly right means nothing.
    static func read(_ line: String) -> Told? {
        guard line.utf8.count <= 2 * longest + 100 else { return nil }
        let words = line.split(separator: " ", omittingEmptySubsequences: false).map(String.init)
        guard let name = words.first else { return nil }
        switch name {
        case "key":
            guard words.count == 8, let text = text(words[7]),
                  let n = numbers(words[1...6], [0...2, 0...1023, 0...1023, 0...1023, 0...0x10FFFF, 0...1])
            else { return nil }
            return .key(action: n[0], mods: n[1], used: n[2], code: n[3], plain: n[4], composing: n[5] == 1, text: text.text)
        case "mark":
            guard words.count == 2, let text = text(words[1]) else { return nil }
            return .mark(text.text)
        default: break
        }
        let rest = words.dropFirst()
        let far = -10_000_000...10_000_000, flag = 0...1, mods = 0...1023
        let ranges: [String: [ClosedRange<Int>]] = [
            "size": [1...20_000, 1...20_000, 1...8], "look": [flag, 0...0xFFFFFF], "show": [flag], "focus": [flag],
            "pick": [0...Agent.allCases.count - 1], "again": [], "unload": [0...Agent.allCases.count - 1],
            "quit": [0...Agent.allCases.count - 1], "mouse": [far, far, mods], "button": [flag, 1...3, mods],
            "wheel": [far, far, 0...15],
        ]
        guard let range = ranges[name], let n = numbers(rest, range) else { return nil }
        switch name {
        case "size": return .size(n[0], n[1], scale: n[2])
        case "look": return .look(dark: n[0] == 1, color: UInt32(n[1]))
        case "show": return .show(n[0] == 1)
        case "focus": return .focus(n[0] == 1)
        case "pick": return .pick(n[0])
        case "again": return .again
        case "unload": return .unload(n[0])
        case "quit": return .quit(n[0])
        case "mouse": return .mouse(n[0], n[1], mods: n[2])
        case "button": return .button(down: n[0] == 1, button: n[1], mods: n[2])
        default: return .wheel(n[0], n[1], how: n[2])
        }
    }

    private static func numbers(_ words: ArraySlice<String>, _ ranges: [ClosedRange<Int>]) -> [Int]? {
        let numbers = words.compactMap { word in
            word.utf8.count <= 9 && word.utf8.allSatisfy({ (48...57).contains($0) || $0 == 45 }) ? Int(word) : nil
        }
        guard words.count == ranges.count, numbers.count == ranges.count,
              zip(numbers, ranges).allSatisfy({ $1.contains($0) })
        else { return nil }
        return numbers
    }

    /// Text comes as the numbers of its bytes, so it can't be read as anything else. "-" is none.
    private static func text(_ word: String) -> (text: String?, Void)? {
        if word == "-" { return (nil, ()) }
        let digits = Array(word.utf8)
        guard digits.count.isMultiple(of: 2), !digits.isEmpty, digits.count <= 2 * longest else { return nil }
        let value = { (digit: UInt8) -> UInt8? in
            switch digit {
            case 48...57: digit - 48
            case 97...102: digit - 87
            default: nil
            }
        }
        var bytes: [UInt8] = []
        for index in stride(from: 0, to: digits.count, by: 2) {
            guard let high = value(digits[index]), let low = value(digits[index + 1]) else { return nil }
            bytes.append(high << 4 | low)
        }
        guard !bytes.contains(0), let text = String(validatingUTF8: bytes.map(CChar.init(bitPattern:)) + [0]) else { return nil }
        return (text, ())
    }

    /// Follows the browser until it is gone, and then ends with everything in it.
    static func listen() {
        Thread.detachNewThread {
            while let line = readLine() {
                guard let told = read(line) else { continue }
                DispatchQueue.main.async { MainActor.assumeIsolated { Screen.shared.follow(told) } }
            }
            DispatchQueue.main.async { exit(0) }
        }
    }

    enum Said {
        /// The layer to show, by the window server's number for it.
        case picture(UInt32)
        /// Which agents are there, which run and which have a session to go back to,
        /// a bit for each, and the one that is picked, or -1.
        case agents(installed: Int, running: Int, kept: Int, picked: Int)
        case cursor(Int)
        /// Where an input method's own window goes, in points from the top left.
        case caret(Int, Int, Int)
    }

    static func say(_ said: Said) {
        let line = switch said {
        case .picture(let id): "picture \(id)\n"
        case .agents(let installed, let running, let kept, let picked): "agents \(installed) \(running) \(kept) \(picked)\n"
        case .cursor(let kind): "cursor \(kind)\n"
        case .caret(let x, let y, let height): "caret \(x) \(y) \(height)\n"
        }
        _ = line.withCString { write(1, $0, strlen($0)) }
    }
}
