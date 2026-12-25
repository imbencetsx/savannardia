// What the browser shows: a layer of this program, which the window server draws
// inside the browser's window, as it does with what Chromium's own helper draws.
// It is clear, so the panel's own colour is behind the words.

import AppKit

@MainActor
final class Screen {
    static let shared = Screen()
    private let root = CALayer()
    private let context: NSObject

    private var size = (width: 1, height: 1, scale: 2)
    private var shown = false
    private var focused = false
    private var installed: [Agent]?
    private var picked: Agent?
    private var terminals: [Agent: Terminal] = [:]
    private var current: Terminal? { picked.flatMap { terminals[$0] } }

    private init() {
        for folder in [Agent.home, Agent.folder] {
            try? FileManager.default.createDirectory(
                atPath: folder, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        }
        typealias Connection = @convention(c) () -> UInt32
        typealias Make = @convention(c) (AnyClass, Selector, UInt32, NSDictionary) -> NSObject?
        let make = NSSelectorFromString("contextWithCGSConnection:options:")
        guard let kind = NSClassFromString("CAContext"),
              let connection = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "CGSMainConnectionID"),
              let method = class_getClassMethod(kind, make),
              let context = unsafeBitCast(method_getImplementation(method), to: Make.self)(
                  kind, make, unsafeBitCast(connection, to: Connection.self)(), [:])
        else { exit(1) }
        self.context = context
        root.anchorPoint = .zero
        root.isGeometryFlipped = true
        context.setValue(root, forKey: "layer")
        Link.say(.picture((context.value(forKey: "contextId") as? NSNumber)?.uint32Value ?? 0))
        Agent.readShell {
            DispatchQueue.main.async { MainActor.assumeIsolated { Screen.shared.found() } }
        }
    }

    func follow(_ told: Told) {
        switch told {
        case .size(let width, let height, let scale):
            size = (width, height, scale)
            fit()
        case .look(let dark, let color):
            Ghostty.dress(dark: dark, color: color)
        case .show(let shown):
            self.shown = shown
            current?.show(shown)
        case .focus(let focused):
            self.focused = focused
            current?.focus(focused)
        case .pick(let index):
            pick(Agent.allCases[index])
        case .again:
            if let picked {
                end(picked, for: .good)
                pick(picked)
            }
        case .unload(let index):
            end(Agent.allCases[index], for: .now)
        case .quit(let index):
            end(Agent.allCases[index], for: .good)
        case .key(let action, let mods, let used, let code, let plain, let composing, let text):
            current?.key(action: action, mods: mods, used: used, code: code, plain: plain, composing: composing, text: text)
        case .mark(let text):
            current?.mark(text)
        case .mouse(let x, let y, let mods):
            current?.mouse(Double(x) / 100, Double(y) / 100, mods: mods)
        case .button(let down, let button, let mods):
            current?.button(down: down, button: button, mods: mods)
        case .wheel(let x, let y, let how):
            current?.wheel(Double(x) / 100, Double(y) / 100, how: how)
        }
    }

    private func still(_ change: () -> Void) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        change()
        CATransaction.commit()
    }

    private func fit() {
        still {
            root.bounds = CGRect(x: 0, y: 0, width: Double(size.width) / Double(size.scale), height: Double(size.height) / Double(size.scale))
            terminals.values.forEach { $0.fit(size.width, size.height, scale: size.scale) }
        }
    }

    // MARK: The agents

    private func found() {
        installed = Agent.allCases.filter { $0.path != nil }
        // Settings only offer these.
        let names = installed?.map(\.rawValue).joined(separator: " ")
        try? names?.write(toFile: Agent.home + "/installed", atomically: true, encoding: .utf8)
        tell()
    }

    private func pick(_ agent: Agent) {
        guard installed?.contains(agent) == true else { return }
        current?.show(false)
        if picked != agent { current?.focus(false) }
        picked = agent
        if terminals[agent] == nil, let terminal = Terminal(agent, scale: size.scale) {
            terminals[agent] = terminal
            if let layer = terminal.view.layer { root.addSublayer(layer) }
        }
        still { terminals.forEach { $1.view.layer?.isHidden = $0 != agent } }
        fit()
        current?.show(shown)
        current?.focus(focused)
        tell()
    }

    private enum Span { case now, good }

    private func end(_ agent: Agent, for span: Span) {
        if span == .good { agent.quitSession() }
        terminals.removeValue(forKey: agent)?.end()
        if picked == agent { picked = nil }
        tell()
    }

    /// The agent was quit in the terminal, with its session.
    func ended(_ terminal: Terminal) {
        if terminals[terminal.agent] === terminal { end(terminal.agent, for: .good) }
    }

    private func tell() {
        let bits = { (agents: any Collection<Agent>) in
            agents.reduce(0) { $0 | 1 << Agent.allCases.firstIndex(of: $1)! }
        }
        Link.say(.agents(
            installed: bits(installed ?? []), running: bits(Array(terminals.keys)),
            kept: bits(Agent.allCases.filter(\.hasSession)),
            picked: picked.flatMap { Agent.allCases.firstIndex(of: $0) } ?? -1))
    }
}
