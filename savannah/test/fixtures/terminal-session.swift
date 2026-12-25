// Built with terminal/Session.swift by terminal.test.mjs: which session an agent goes on with.
import Foundation
import SQLite3

enum Agent: String, CaseIterable {
    case claude, codex, opencode, agy
    static let home = CommandLine.arguments[1] + "/My da\u{308}ta🦁.x/terminal"
    static let folder = home + "/files"
    nonisolated(unsafe) static var listed = ""
    func json(_ value: Any) -> String { "\"\(value)\"" }
    static func run(_ path: String, _ arguments: [String], patience: Double, until end: String? = nil) -> Data { Data(listed.utf8) }
}

@main enum Check {
    static func main() {
        let files = FileManager.default, root = CommandLine.arguments[1]
        var failed = 0
        func expect(_ what: String, _ found: String?, _ wanted: String?) {
            if found != wanted { failed += 1; print("wrong: \(what) -> \(found ?? "none")") }
        }
        func write(_ file: String, _ text: String, _ made: Double, _ written: Double) {
            try! files.createDirectory(atPath: (file as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
            files.createFile(atPath: file, contents: Data(text.utf8))
            let now = Date()
            try! files.setAttributes([.creationDate: now + made, .modificationDate: now + written], ofItemAtPath: file)
        }
        let id = { (n: Int) in "0000000\(n)-0000-4000-8000-000000000000" }
        setenv("CLAUDE_CONFIG_DIR", root + "/claude", 1)
        setenv("CODEX_HOME", root + "/codex", 1)
        setenv("CFFIXED_USER_HOME", root, 1)

        for agent in Agent.allCases {
            expect("\(agent) before", agent.hasSession ? "kept" : nil, nil)
            expect("\(agent) at first", agent.session(""), nil)
            expect("\(agent) begun", agent.hasSession ? "kept" : nil, "kept")
            expect("\(agent) with nothing said", agent.session(""), nil)
        }

        // As Claude Code names it, in JavaScript: 🦁 is two letters there, and an accent of its own is one.
        let project = root + "/claude/projects/" + root.map { $0.isLetter || $0.isNumber ? String($0) : "-" }.joined() + "-My-da-ta---x-terminal-files"
        write("\(project)/\(id(1)).jsonl", "", -60, 90)
        write("\(project)/\(id(2)).jsonl", "", 10, 20)
        write("\(project)/\(id(3)).jsonl", "", 11, 30)
        write("\(project)/notes.jsonl", "", 12, 40)
        expect("claude", Agent.claude.session(""), id(3))

        let day = root + "/codex/sessions/2026/01/02/rollout-2026-01-02T03-04-05-"
        write("\(day)\(id(4)).jsonl", "{\"cwd\":\"\(Agent.folder)\"}", 10, 20)
        write("\(day)\(id(5)).jsonl", "{\"cwd\":\"/elsewhere\"}", 10, 30)
        expect("codex", Agent.codex.session(""), id(4))

        let later = Int(Date().timeIntervalSince1970 * 1000) + 10_000
        Agent.listed = """
        [{"id":"ses_old","directory":"\(Agent.folder)","created":1000,"updated":\(later + 9)},
         {"id":"ses_other","directory":"/elsewhere","created":\(later),"updated":\(later + 9)},
         {"id":"ses_ours","directory":"\(Agent.folder)","created":\(later),"updated":\(later)}]
        """
        expect("opencode", Agent.opencode.session(""), "ses_ours")

        let kept = NSHomeDirectory() + "/.gemini/antigravity-cli"
        guard kept.hasPrefix(root) else { print("not the test's own home"); exit(1) }
        write("\(kept)/conversations/\(id(6)).db", "", 10, 20)
        write("\(kept)/conversations/\(id(7)).db", "", 10, 30)
        var base: OpaquePointer?
        sqlite3_open(kept + "/conversation_summaries.db", &base)
        let place = URL(fileURLWithPath: Agent.folder).absoluteString
        let rows = "INSERT INTO conversation_summaries VALUES ('\(id(6))', '[\"\(place)\"]', ''), ('\(id(7))', '[\"file:///elsewhere\"]', '')"
        sqlite3_exec(base, "CREATE TABLE conversation_summaries (conversation_id, workspace_uris, parent_conversation_id); \(rows)", nil, nil, nil)
        sqlite3_close(base)
        expect("agy", Agent.agy.session(""), id(6))

        for agent in Agent.allCases {
            agent.quitSession()
            expect("\(agent) once quit", agent.hasSession ? "kept" : nil, nil)
            expect("\(agent) after that", agent.session(""), nil)
        }
        exit(failed == 0 ? 0 : 1)
    }
}
