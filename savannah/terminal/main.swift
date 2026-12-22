// Savannah's terminal: a program of its own that has no window. It draws into a
// layer the browser shows in its side panel (savannah/src/ui/terminal.swift), is
// told what the user presses there (Link.swift), and runs one of a few fixed
// commands (Agents.swift).

import AppKit

if CommandLine.arguments.dropFirst().first == "--agent" { Agent.become() }
Start.apart()
signal(SIGPIPE, SIG_IGN)

let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
_ = MainActor.assumeIsolated { Screen.shared }
Link.listen()
app.run()

enum Start {
    /// Starts again as a program that answers for itself. Until then macOS counts
    /// it as the browser, and an agent would have the browser's camera, microphone
    /// and files. No file the browser has open comes along.
    static func apart() {
        let mark = "SAVANNAH_APART"
        if getenv(mark) != nil {
            unsetenv(mark)
            return
        }
        typealias Disclaim = @convention(c) (UnsafeMutablePointer<posix_spawnattr_t?>, Int32) -> Int32
        guard let symbol = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "responsibility_spawnattrs_setdisclaim"),
              let path = Bundle.main.executablePath
        else { exit(1) }
        var attributes: posix_spawnattr_t?
        var files: posix_spawn_file_actions_t?
        posix_spawnattr_init(&attributes)
        posix_spawn_file_actions_init(&files)
        posix_spawnattr_setflags(&attributes, Int16(POSIX_SPAWN_SETEXEC | POSIX_SPAWN_CLOEXEC_DEFAULT))
        for file in 0...2 { posix_spawn_file_actions_addinherit_np(&files, Int32(file)) }
        guard unsafeBitCast(symbol, to: Disclaim.self)(&attributes, 1) == 0 else { exit(1) }
        setenv(mark, "1", 1)
        var arguments: [UnsafeMutablePointer<CChar>?] = [strdup(path), nil]
        posix_spawn(nil, path, &files, &attributes, &arguments, environ)
        exit(1)
    }
}
