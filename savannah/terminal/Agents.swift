// What the terminal can run: these four, started as below and in no other way.
//
// An agent reads pages through savannardia's MCP server, and a page can try to
// talk it into things. So each starts without a shell and without the other
// servers of its user, in a folder of its own. That is what keeps a page from
// running anything here, so an agent that can't be started like that isn't.
// Within that they work without asking, unless `terminalNeverAsks` is off:
// with the browser, and with files in their own folder. Never pass a flag that
// skips every question: those also allow what isn't named here.
// Linux and Windows have the same in program/src/agents.rs; change both together.

import Foundation

enum Agent: String, CaseIterable {
    case claude, codex, opencode, agy

    var name: String {
        switch self {
        case .claude: "Claude Code"
        case .codex: "Codex"
        case .opencode: "OpenCode"
        case .agy: "Antigravity"
        }
    }

    // MARK: Where things are

    static let data = ProcessInfo.processInfo.environment["ARDIA_DATA_DIR"] ?? ""
    static let home = data + "/terminal"
    static let folder = home + "/files"
    /// The browser's own command, which is its MCP server too: this program is
    /// in Contents/Helpers/Terminal.app/Contents/MacOS of the browser.
    static let command: String = {
        var url = URL(fileURLWithPath: Bundle.main.executablePath ?? "")
        for _ in 0..<5 { url.deleteLastPathComponent() }
        return url.appendingPathComponent("Resources/Savannah/savannardia").path
    }()

    /// How to use the browser and find the page the user is on, which every agent
    /// starts with. It comes from the app, so nothing an agent writes changes it.
    private static let lessons = Bundle.main.url(forResource: "browser", withExtension: "md")
    private static var lesson: String { lessons.flatMap { try? String(contentsOf: $0, encoding: .utf8) } ?? "" }

    /// "Never ask" in the settings. Settings that can't be read count as off.
    private static var neverAsks: Bool {
        let file = data + "/savannah.json"
        guard let text = FileManager.default.contents(atPath: file) else { return access(file, F_OK) != 0 && errno == ENOENT }
        guard let settings = try? JSONSerialization.jsonObject(with: text) as? [String: Any] else { return false }
        guard let never = settings["terminalNeverAsks"] else { return true }
        return never as? NSNumber === kCFBooleanTrue
    }

    var path: String? {
        for folder in (getenv("PATH").map { String(cString: $0) } ?? "").split(separator: ":") {
            let file = "\(folder)/\(rawValue)"
            var isFolder: ObjCBool = false
            if file.hasPrefix("/"), access(file, X_OK) == 0,
               FileManager.default.fileExists(atPath: file, isDirectory: &isFolder), !isFolder.boolValue { return file }
        }
        return nil
    }

    /// Where agents install themselves, for a PATH that is only set for interactive shells.
    private static let folders = [
        ".local/bin", ".opencode/bin", ".bun/bin", ".npm-global/bin", ".volta/bin", "Library/pnpm", "Library/pnpm/bin",
    ]

    /// Takes over what the login shell sets up, PATH above all: a program that
    /// Finder started has next to none of it. Not an interactive one, whose
    /// settings may do anything, such as open a file macOS first asks about.
    static func readShell(then done: @escaping @Sendable () -> Void) {
        DispatchQueue.global(qos: .userInitiated).async {
            let shell = ProcessInfo.processInfo.environment["SHELL"] ?? "/bin/zsh"
            let mark = "savannah-\(UUID().uuidString)"
            let output = run(shell, ["-lc", "printf '%s\\0' \(mark); /usr/bin/env -0; printf '%s' \(mark)"], patience: 5, until: mark)
            let parts = output.split(separator: 0).map { String(decoding: $0, as: UTF8.self) }
            if let start = parts.firstIndex(where: { $0.hasSuffix(mark) }) {
                for part in parts[(start + 1)...] {
                    guard let equals = part.firstIndex(of: "=") else { continue }
                    let name = String(part[..<equals])
                    let own = ["ARDIA_DATA_DIR", "PWD", "OLDPWD", "SHLVL", "TERM", "_"]
                    if own.contains(name) || name.hasPrefix("DYLD_") || name.hasPrefix("SAVANNAH_") { continue }
                    setenv(name, String(part[part.index(after: equals)...]), 1)
                }
            }
            let more = folders.map { NSHomeDirectory() + "/" + $0 } + ["/opt/homebrew/bin", "/usr/local/bin"]
            setenv("PATH", ([ProcessInfo.processInfo.environment["PATH"] ?? "/usr/bin:/bin"] + more).joined(separator: ":"), 1)
            done()
        }
    }

    // MARK: How each is started

    /// How Ghostty starts this program again, to become an agent.
    static func command(for program: String) -> String {
        guard program.contains(" ") else { return "direct:\(program) --agent" }
        return "shell:'\(program.replacingOccurrences(of: "'", with: "'\\''"))' --agent"
    }

    private static let server = "savannardia"

    /// Becomes the agent that `SAVANNAH_AGENT` names, in the terminal it is in.
    static func become() -> Never {
        guard let agent = getenv("SAVANNAH_AGENT").flatMap({ Agent(rawValue: String(cString: $0)) }),
              let path = agent.path
        else { stop("That agent isn't installed.") }
        unsetenv("SAVANNAH_AGENT")
        chdir(folder)
        // What `login` says about the last login goes, from above the first line too.
        print("\u{1B}[H\u{1B}[2J\u{1B}[3J", terminator: "")
        fflush(stdout)
        let session = agent.session(path)
        let arguments = [path] + agent.locked(path, session)
        var list = arguments.map { strdup($0) } + [nil]
        execv(path, &list)
        stop("\(agent.name) couldn't be started.")
    }

    private static func stop(_ why: String) -> Never {
        print(why)
        exit(1)
    }

    private func locked(_ path: String, _ session: String?) -> [String] {
        let tools: [String: Any] = ["command": Agent.command, "args": ["mcp"], "env": ["ARDIA_DATA_DIR": Agent.data]]
        let free = Agent.neverAsks
        switch self {
        case .claude:
            // What isn't in the list is refused then.
            let allowed = "mcp__\(Agent.server),Read,Glob,Grep,Edit,Write,WebSearch"
            return [
                "--restricted", "--strict-mcp-config", "--mcp-config", json(["mcpServers": [Agent.server: tools]]),
                "--append-system-prompt", Agent.lesson,
            ] + (free ? ["--permission-mode", "dontAsk", "--allowed-tools", allowed] : []) + (session.map { ["--resume", $0] } ?? [])

        case .codex:
            // It adds to the servers in its settings, so the others are turned off by name.
            // Those of plugins go with the plugins, and can't be named.
            let off = [
                "shell_tool", "unified_exec", "shell_snapshot", "plugins", "hooks", "apps",
                "computer_use", "browser_use", "browser_use_external", "in_app_browser", "in_app_local_automation",
                "tui_workspace", "skill_mcp_dependency_install",
            ].flatMap { ["-c", "features.\($0)=false"] }
            guard let listed = try? JSONSerialization.jsonObject(with: Agent.run(path, off + ["mcp", "list", "--json"], patience: 20)),
                  let servers = (listed as? [[String: Any]])?.map({ $0["name"] as? String ?? "" }),
                  servers.allSatisfy({ $0.range(of: "^[A-Za-z0-9_-]+$", options: .regularExpression) != nil })
            else { Agent.stop("Codex's other MCP servers couldn't be turned off, so it wasn't started.") }
            let ours = "mcp_servers.\(Agent.server)"
            // Its own server, which can start other threads and those without these limits, isn't listed.
            let its = "mcp_servers.codex_tui={url=\"http://127.0.0.1:1\",enabled=false}"
            let settings = [its, "developer_instructions=\(json(Agent.lesson))"] + servers.filter { $0 != Agent.server }.map { "mcp_servers.\($0).enabled=false" } + [
                "\(ours).command=\(json(Agent.command))", "\(ours).args=[\"mcp\"]", "\(ours).enabled=true",
                "\(ours).env={ARDIA_DATA_DIR=\(json(Agent.data))}",
            ] + (free ? [
                "\(ours).default_tools_approval_mode=\"approve\"",
                "sandbox_workspace_write.exclude_slash_tmp=true", "sandbox_workspace_write.exclude_tmpdir_env_var=true",
            ] : [])
            let limits = free ? ["--sandbox", "workspace-write", "--ask-for-approval", "never"] : ["--sandbox", "read-only", "--ask-for-approval", "on-request"]
            return (session.map { ["resume", $0] } ?? []) + limits + ["--no-daemon"] + off + settings.flatMap { ["-c", $0] }

        case .opencode:
            var may = [
                "*": "ask", "read": "allow", "list": "allow", "glob": "allow", "grep": "allow",
                "bash": "deny", "webfetch": "deny", "external_directory": "deny",
            ]
            // The servers of the user's own settings are there too, and still ask.
            if free { for tool in ["\(Agent.server)_*", "edit", "websearch", "task", "todowrite", "question"] { may[tool] = "allow" } }
            let settings: [String: Any] = [
                "permission": may,
                "instructions": [Agent.lessons?.path ?? ""],
                "mcp": [Agent.server: [
                    "type": "local", "enabled": true, "command": [Agent.command, "mcp"],
                    "environment": ["ARDIA_DATA_DIR": Agent.data],
                ]],
            ]
            setenv("OPENCODE_CONFIG_CONTENT", json(settings), 1)
            // Settings and plugins in its folder, which it could have written itself.
            setenv("OPENCODE_DISABLE_PROJECT_CONFIG", "1", 1)
            return ["--standalone"] + (session.map { ["--session", $0] } ?? [])

        case .agy:
            offerServer(path)
            // The name of a file only Antigravity reads.
            try? Agent.lesson.write(toFile: Agent.folder + "/GEMINI.md", atomically: true, encoding: .utf8)
            // In .agents are hooks, which are commands.
            var rules = ["deny": ["command(*)", "write_file(\(Agent.folder)/.agents)", "write_file(\(Agent.folder)/.gemini)"]]
            if free { rules["allow"] = ["mcp(\(Agent.server)/*)", "read_file(\(Agent.folder))", "write_file(\(Agent.folder))"] }
            return ["--sandbox", "--settings", json(["permissions": rules, "enableTerminalSandbox": true])]
                + (session.map { ["--conversation", $0] } ?? [])
        }
    }

    /// Antigravity takes MCP servers from its own settings only, so it asks before it changes those.
    private func offerServer(_ path: String) {
        let settings = NSHomeDirectory() + "/.gemini/config/mcp_config.json"
        let asked = Agent.home + "/agy-asked"
        if let text = try? String(contentsOfFile: settings, encoding: .utf8), text.contains("\"\(Agent.server)\"") { return }
        guard access(asked, F_OK) != 0 else { return }
        print("Antigravity only uses MCP servers from its own settings.")
        print("Add savannardia there, so it can use this browser? [y/N] ", terminator: "")
        fflush(stdout)
        guard let answer = readLine() else { exit(0) }
        FileManager.default.createFile(atPath: asked, contents: nil)
        if answer.lowercased().hasPrefix("y") { _ = Agent.run(path, ["mcp", "add", Agent.server, Agent.command, "mcp"], patience: 20) }
    }

    func json(_ value: Any) -> String {
        let data = try? JSONSerialization.data(withJSONObject: value, options: [.fragmentsAllowed, .withoutEscapingSlashes, .sortedKeys])
        return String(decoding: data ?? Data(), as: UTF8.self)
    }

    /// The most of what a program prints that is kept.
    private static let mostSaid = 16 << 20

    /// What a program prints in the time it is given, however much there is still to read. `end` comes twice, and nothing is waited for after
    /// it: what a shell starts in the background may keep its output open for good.
    static func run(_ path: String, _ arguments: [String], patience: Double, until end: String? = nil) -> Data {
        let process = Process(), pipe = Pipe()
        process.executableURL = URL(fileURLWithPath: path)
        process.arguments = arguments
        process.standardInput = FileHandle.nullDevice
        process.standardOutput = pipe
        process.standardError = FileHandle.nullDevice
        guard (try? process.run()) != nil else { return Data() }
        let late = Date() + patience
        var output = Data()
        while true {
            // The end of the program isn't the end of what it started, which may hold the pipe for good.
            var ready = pollfd(fd: pipe.fileHandleForReading.fileDescriptor, events: Int16(POLLIN), revents: 0)
            let some = poll(&ready, 1, Int32(max(0, late.timeIntervalSinceNow) * 1000))
            if some < 0, errno == EINTR { continue }
            guard some > 0, late.timeIntervalSinceNow > 0, output.count < mostSaid else {
                process.terminate()
                break
            }
            let more = pipe.fileHandleForReading.availableData
            if more.isEmpty { break }
            output.append(more)
            if let end = end.map({ Data($0.utf8) }), let first = output.range(of: end),
               output.range(of: end, in: first.upperBound..<output.endIndex) != nil { break }
        }
        return output
    }
}
