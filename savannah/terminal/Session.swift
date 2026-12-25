// An agent's session, which lasts until it is quit: unloading the agent, or
// quitting the browser, ends the program, and the next start goes on with it.
//
// All that is kept here is when it began, as the date of an empty file. The
// agents keep what was said themselves, so the session is the last one that was
// begun since, in the terminal's folder. Where one keeps it may change with an
// update: then nothing is found, and it starts anew.

import Foundation
import SQLite3

extension Agent {
    private var mark: String { Agent.home + "/sessions/" + rawValue }

    /// Whether there is one to go back to.
    var hasSession: Bool { access(mark, F_OK) == 0 }

    func quitSession() { unlink(mark) }

    /// The session to go on with. None begins one.
    func session(_ path: String) -> String? {
        if let began = (try? FileManager.default.attributesOfItem(atPath: mark))?[.modificationDate] as? Date {
            return last(since: began, path)
        }
        try? FileManager.default.createDirectory(atPath: Agent.home + "/sessions", withIntermediateDirectories: true)
        FileManager.default.createFile(atPath: mark, contents: nil)
        return nil
    }

    private func last(since began: Date, _ path: String) -> String? {
        let home = NSHomeDirectory()
        let set = { (name: String) in getenv(name).map { String(cString: $0) } }
        switch self {
        case .claude:
            // As it is named in JavaScript, by UTF-16.
            let name = String(Agent.folder.utf16.map { unit in
                Unicode.Scalar(unit).map(Character.init).flatMap { $0.isASCII && ($0.isLetter || $0.isNumber) ? $0 : nil } ?? "-"
            })
            return newest(in: (set("CLAUDE_CONFIG_DIR") ?? home + "/.claude") + "/projects/" + name, "jsonl", since: began)
        case .codex:
            return newest(in: (set("CODEX_HOME") ?? home + "/.codex") + "/sessions", "jsonl", since: began) { file in
                guard let handle = FileHandle(forReadingAtPath: file), let start = try? handle.read(upToCount: 4096) else { return false }
                return String(decoding: start, as: UTF8.self).contains("\"cwd\":\(self.json(Agent.folder))")
            }
        case .opencode:
            struct Listed: Decodable { let id: String, directory: String, created: Double, updated: Double }
            let list = Agent.run(path, ["session", "list", "--standalone", "--format", "json", "-n", "20"], patience: 8)
            let all = (try? JSONDecoder().decode([Listed].self, from: list)) ?? []
            return all.filter { $0.directory == Agent.folder && $0.created / 1000 >= began.timeIntervalSince1970 }
                .max { $0.updated < $1.updated }?.id
        case .agy:
            let kept = home + "/.gemini/antigravity-cli"
            let ours = Agent.conversations(kept + "/conversation_summaries.db")
            return newest(in: kept + "/conversations", "db", since: began) { ours.contains(Agent.id(of: $0) ?? "") }
        }
    }

    /// The id at the end of a file's name.
    private static func id(of file: String) -> String? {
        let name = String(((file as NSString).lastPathComponent as NSString).deletingPathExtension.suffix(36))
        return UUID(uuidString: name) == nil ? nil : name
    }

    /// The file last written to, of those made since and that `ours` takes, by its id.
    private func newest(in folder: String, _ kind: String, since began: Date, ours: (String) -> Bool = { _ in true }) -> String? {
        let keys: [URLResourceKey] = [.creationDateKey, .contentModificationDateKey]
        let all = FileManager.default.enumerator(at: URL(fileURLWithPath: folder), includingPropertiesForKeys: keys)
        var found: [(id: String, file: String, written: Date)] = []
        while let file = all?.nextObject() as? URL {
            guard file.pathExtension == kind, let id = Agent.id(of: file.path),
                  let dates = try? file.resourceValues(forKeys: Set(keys)),
                  let made = dates.creationDate, let written = dates.contentModificationDate, made >= began
            else { continue }
            found.append((id, file.path, written))
        }
        return found.sorted { $0.written > $1.written }.first { ours($0.file) }?.id
    }

    /// Antigravity's conversations in the terminal's folder.
    private static func conversations(_ file: String) -> Set<String> {
        var base: OpaquePointer?, rows: OpaquePointer?
        defer {
            sqlite3_finalize(rows)
            sqlite3_close(base)
        }
        let ask = "SELECT conversation_id, workspace_uris FROM conversation_summaries WHERE parent_conversation_id = ''"
        guard sqlite3_open_v2(file, &base, SQLITE_OPEN_READONLY, nil) == SQLITE_OK,
              sqlite3_prepare_v2(base, ask, -1, &rows, nil) == SQLITE_OK
        else { return [] }
        var ids: Set<String> = []
        while sqlite3_step(rows) == SQLITE_ROW {
            guard let id = sqlite3_column_text(rows, 0), let places = sqlite3_column_text(rows, 1) else { continue }
            let written = String(cString: places).replacingOccurrences(of: "\\/", with: "/")
            if (written.removingPercentEncoding ?? written).contains(Agent.folder) { ids.insert(String(cString: id)) }
        }
        return ids
    }
}
