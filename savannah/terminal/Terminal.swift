// One terminal, drawn and run by Ghostty's library.

import AppKit
import GhosttyKit

@MainActor
enum Ghostty {
    private static var app: ghostty_app_t?
    private static var config: ghostty_config_t?
    private static var look: (dark: Bool, color: UInt32)?

    /// The sixteen colours for a light panel. Ghostty's own are for a dark one. Its
    /// `minimum-contrast` is no help: over a clear background it makes dark words white.
    private static let light = [
        "1d1d1f", "c4281c", "1d7a3c", "8a6100", "1f5fc4", "8b3fb5", "0f7480", "6b6b70",
        "56565b", "d93a2b", "27924a", "a07200", "2f74e0", "a04fcb", "15899a", "3a3a3d",
    ].enumerated().map { "palette = \($0)=#\($1)" }.joined(separator: "\n")

    /// Its settings are these and never the user's own Ghostty's, which may name commands to run.
    private static func settings(dark: Bool, color: UInt32) -> String {
        let program = Bundle.main.executablePath ?? ""
        let command = program.contains(" ") ? "shell:'\(program)' --agent" : "direct:\(program) --agent"
        return """
        command = \(command)
        background = \(String(format: "%06x", color))
        background-opacity = 0
        foreground = \(dark ? "ececee" : "1d1d1f")
        cursor-color = \(dark ? "ececee" : "1d1d1f")
        \(dark ? "" : light)
        font-size = 12.5
        window-padding-x = 10
        window-padding-y = 4
        term = xterm-256color
        shell-integration = none
        clipboard-read = deny
        clipboard-paste-protection = true
        title-report = false
        mouse-hide-while-typing = true
        macos-applescript = false
        auto-update = off
        keybind = clear
        keybind = super+c=copy_to_clipboard
        keybind = super+v=paste_from_clipboard
        keybind = super+a=select_all
        keybind = super+k=clear_screen
        keybind = super+equal=increase_font_size:1
        keybind = super+plus=increase_font_size:1
        keybind = super+minus=decrease_font_size:1
        keybind = super+zero=reset_font_size
        keybind = super+arrow_left=text:\\x01
        keybind = super+arrow_right=text:\\x05
        keybind = super+backspace=text:\\x15
        keybind = alt+arrow_left=esc:b
        keybind = alt+arrow_right=esc:f

        """
    }

    /// The library, started the first time it is asked for.
    static func ready() -> ghostty_app_t? {
        if let app { return app }
        guard ghostty_init(UInt(CommandLine.argc), CommandLine.unsafeArgv) == GHOSTTY_SUCCESS else { return nil }
        config = read()
        var runtime = ghostty_runtime_config_s(
            userdata: nil,
            supports_selection_clipboard: false,
            wakeup_cb: { _ in DispatchQueue.main.async { MainActor.assumeIsolated { Ghostty.tick() } } },
            action_cb: { _, target, action in MainActor.assumeIsolated { Ghostty.act(target, action) } },
            read_clipboard_cb: { view, _, state, _, _, _ in MainActor.assumeIsolated { Terminal.of(view).paste(state) } },
            confirm_read_clipboard_cb: { view, _, state, _ in
                // What would run by itself as it is pasted isn't pasted.
                MainActor.assumeIsolated {
                    if let surface = Terminal.of(view).surface { ghostty_surface_deny_clipboard_request(surface, state) }
                    NSSound.beep()
                }
            },
            write_clipboard_cb: { _, _, contents, count, ask in
                guard !ask, let contents else { return }
                for item in UnsafeBufferPointer(start: contents, count: count) where String(cString: item.mime) == "text/plain" {
                    let text = String(decoding: UnsafeRawBufferPointer(start: item.data, count: item.len), as: UTF8.self)
                    NSPasteboard.general.clearContents()
                    NSPasteboard.general.setString(text, forType: .string)
                }
            },
            close_surface_cb: { view, _ in
                MainActor.assumeIsolated {
                    let terminal = Terminal.of(view)
                    DispatchQueue.main.async { MainActor.assumeIsolated { Screen.shared.ended(terminal) } }
                }
            })
        app = ghostty_app_new(&runtime, config)
        return app
    }

    private static func tick() {
        if let app { ghostty_app_tick(app) }
    }

    private static func read() -> ghostty_config_t? {
        let file = Agent.home + "/terminal.conf"
        let look = look ?? (true, 0x1E1E20)
        try? settings(dark: look.dark, color: look.color).write(toFile: file, atomically: true, encoding: .utf8)
        let config = ghostty_config_new()
        ghostty_config_load_file(config, file)
        ghostty_config_finalize(config)
        for index in 0..<ghostty_config_diagnostics_count(config) {
            NSLog("terminal settings: %@", String(cString: ghostty_config_get_diagnostic(config, index).message))
        }
        return config
    }

    /// The panel's colour, for what is drawn by it and for programs that ask for it.
    static func dress(dark: Bool, color: UInt32) {
        if let look, look == (dark, color) { return }
        look = (dark, color)
        guard let app else { return }
        let old = config
        config = read()
        ghostty_app_set_color_scheme(app, dark ? GHOSTTY_COLOR_SCHEME_DARK : GHOSTTY_COLOR_SCHEME_LIGHT)
        ghostty_app_update_config(app, config)
        if let old { ghostty_config_free(old) }
    }

    private static func act(_ target: ghostty_target_s, _ action: ghostty_action_s) -> Bool {
        guard target.tag == GHOSTTY_TARGET_SURFACE else { return false }
        switch action.tag {
        case GHOSTTY_ACTION_MOUSE_SHAPE:
            let shape = action.action.mouse_shape
            Link.say(.cursor(shape == GHOSTTY_MOUSE_SHAPE_TEXT ? 1 : shape == GHOSTTY_MOUSE_SHAPE_POINTER ? 2 : 0))
            return true
        case GHOSTTY_ACTION_OPEN_URL:
            // A click with ⌘ held, and only a web page: it opens in the browser this stands in.
            let link = action.action.open_url
            guard let start = link.url,
                  let url = URL(string: String(decoding: UnsafeRawBufferPointer(start: start, count: Int(link.len)), as: UTF8.self)),
                  ["http", "https"].contains(url.scheme?.lowercased())
            else { return true }
            var browser = Bundle.main.bundleURL
            for _ in 0..<3 { browser.deleteLastPathComponent() }
            NSWorkspace.shared.open([url], withApplicationAt: browser, configuration: NSWorkspace.OpenConfiguration())
            return true
        default:
            return false
        }
    }
}

@MainActor
final class Terminal {
    let agent: Agent
    /// Only there to hold the layer that Ghostty draws in. It is in no window.
    let view = NSView()
    private(set) var surface: ghostty_surface_t?
    private var scale = 2.0

    static func of(_ pointer: UnsafeMutableRawPointer?) -> Terminal {
        Unmanaged<Terminal>.fromOpaque(pointer!).takeUnretainedValue()
    }

    init?(_ agent: Agent, scale: Int) {
        self.agent = agent
        guard let app = Ghostty.ready() else { return nil }
        var config = ghostty_surface_config_new()
        config.platform_tag = GHOSTTY_PLATFORM_MACOS
        config.platform.macos.nsview = Unmanaged.passUnretained(view).toOpaque()
        config.userdata = Unmanaged.passUnretained(self).toOpaque()
        config.scale_factor = Double(scale)
        config.wait_after_command = true
        surface = Agent.folder.withCString { folder in
            "SAVANNAH_AGENT".withCString { key in
                agent.rawValue.withCString { value in
                    var name = ghostty_env_var_s(key: key, value: value)
                    return withUnsafeMutablePointer(to: &name) { name in
                        config.working_directory = folder
                        config.env_vars = name
                        config.env_var_count = 1
                        return ghostty_surface_new(app, &config)
                    }
                }
            }
        }
        guard surface != nil else { return nil }
        view.layer?.anchorPoint = .zero
    }

    /// Ends what runs in it.
    func end() {
        view.layer?.removeFromSuperlayer()
        if let surface { ghostty_surface_free(surface) }
        surface = nil
    }

    func fit(_ width: Int, _ height: Int, scale: Int) {
        guard let surface else { return }
        self.scale = Double(scale)
        view.layer?.contentsScale = self.scale
        view.layer?.frame = CGRect(x: 0, y: 0, width: Double(width) / self.scale, height: Double(height) / self.scale)
        ghostty_surface_set_content_scale(surface, self.scale, self.scale)
        ghostty_surface_set_size(surface, UInt32(width), UInt32(height))
    }

    /// Hidden, it goes on running and stops drawing.
    func show(_ shown: Bool) {
        if let surface { ghostty_surface_set_occlusion(surface, shown) }
    }

    func focus(_ focused: Bool) {
        if let surface { ghostty_surface_set_focus(surface, focused) }
    }

    func paste(_ state: UnsafeMutableRawPointer?) -> ghostty_clipboard_read_result_e {
        guard let surface, let text = NSPasteboard.general.string(forType: .string) else { return GHOSTTY_CLIPBOARD_READ_UNAVAILABLE }
        "text/plain".withCString { mime in
            text.withCString { data in
                var content = ghostty_clipboard_content_s(mime: mime, data: data, len: strlen(data))
                withUnsafePointer(to: &content) { content in
                    var complete = ghostty_clipboard_complete_s(
                        contents: content, contents_len: 1, available: nil, available_len: 0, confirmed: false, remember: false)
                    ghostty_surface_complete_clipboard_request(surface, &complete, state)
                }
            }
        }
        return GHOSTTY_CLIPBOARD_READ_STARTED
    }

    // MARK: What the user does

    private func mods(_ bits: Int) -> ghostty_input_mods_e { ghostty_input_mods_e(UInt32(bits)) }

    func key(action: Int, mods: Int, used: Int, code: Int, plain: Int, composing: Bool, text: String?) {
        guard let surface else { return }
        var key = ghostty_input_key_s()
        key.action = [GHOSTTY_ACTION_RELEASE, GHOSTTY_ACTION_PRESS, GHOSTTY_ACTION_REPEAT][action]
        key.mods = self.mods(mods)
        key.consumed_mods = self.mods(used)
        key.keycode = UInt32(code)
        key.unshifted_codepoint = UInt32(plain)
        key.composing = composing
        guard let text else {
            _ = ghostty_surface_key(surface, key)
            return
        }
        text.withCString {
            key.text = $0
            _ = ghostty_surface_key(surface, key)
        }
    }

    func mark(_ text: String?) {
        guard let surface else { return }
        if let text {
            text.withCString { ghostty_surface_preedit(surface, $0, UInt(strlen($0))) }
        } else {
            ghostty_surface_preedit(surface, nil, 0)
        }
        var x = 0.0, y = 0.0, width = 0.0, height = 0.0
        ghostty_surface_ime_point(surface, &x, &y, &width, &height)
        Link.say(.caret(Int(x), Int(y), Int(height)))
    }

    func mouse(_ x: Double, _ y: Double, mods: Int) {
        if let surface { ghostty_surface_mouse_pos(surface, x, y, self.mods(mods)) }
    }

    func button(down: Bool, button: Int, mods: Int) {
        guard let surface else { return }
        let which = [GHOSTTY_MOUSE_LEFT, GHOSTTY_MOUSE_RIGHT, GHOSTTY_MOUSE_MIDDLE][button - 1]
        _ = ghostty_surface_mouse_button(surface, down ? GHOSTTY_MOUSE_PRESS : GHOSTTY_MOUSE_RELEASE, which, self.mods(mods))
    }

    func wheel(_ x: Double, _ y: Double, how: Int) {
        if let surface { ghostty_surface_mouse_scroll(surface, x, y, ghostty_input_scroll_mods_t(how)) }
    }
}
