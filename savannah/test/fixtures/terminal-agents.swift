// Built with terminal/Agents.swift and terminal/Session.swift by terminal.test.mjs: how an agent is found and started.
import Foundation

@main enum Check {
    static func main() {
        switch CommandLine.arguments[1] {
        case "path": print(Agent.claude.path ?? "none")
        case "run": print(String(decoding: Agent.run("/bin/sh", ["-c", "echo said; sleep 30 &"], patience: 1), as: UTF8.self), terminator: "")
        case "flood": print(Agent.run("/usr/bin/yes", [], patience: 1).count)
        case "command": print(Agent.command(for: CommandLine.arguments[2]))
        default: Agent.become()
        }
    }
}
