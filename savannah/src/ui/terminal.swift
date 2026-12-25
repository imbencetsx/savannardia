// The terminal's place in the browser's own window: a view that shows the layer
// the terminal program draws in, and hands it what the user does there. The
// program (savannah/terminal) starts the first time the view is asked for.
//
// Only what the user really did is handed on. macOS marks a key or a click with
// the program that made it up, if one did, and none that this one made is taken:
// so nothing in the browser, a page, a plugin or its command, can type there.

import AppKit

/// The browser's half in Rust hears of the key, with the window's number, of the agents, and of a right click.
private var pressed: (@convention(c) (Int) -> Void)?
private var changed: (@convention(c) (Int32, Int32, Int32, Int32) -> Void)?
private var asked: (@convention(c) () -> Void)?
private var program = ""
private var folder = ""

private func byTheUser(_ event: NSEvent) -> Bool {
  guard let source = event.cgEvent?.getIntegerValueField(.eventSourceUnixProcessID) else { return false }
  return source != Int64(getpid())
}

@_cdecl("savannah_terminal_prepare")
public func savannahTerminalPrepare(
  _ path: UnsafePointer<CChar>, _ data: UnsafePointer<CChar>, _ onKey: @escaping @convention(c) (Int) -> Void,
  _ onChange: @escaping @convention(c) (Int32, Int32, Int32, Int32) -> Void, _ onMenu: @escaping @convention(c) () -> Void
) {
  guard pressed == nil else { return }
  (program, folder, pressed, changed, asked) = (String(cString: path), String(cString: data), onKey, onChange, onMenu)
  // ⌃⌘T, and nothing else, opens it. It isn't one of the browser's commands, which can be run in other ways.
  NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
    guard event.keyCode == 17, event.modifierFlags.intersection([.command, .control, .option, .shift]) == [.command, .control],
      byTheUser(event)
    else { return event }
    if !event.isARepeat {
      var window = event.window ?? NSApp.mainWindow
      while let parent = window?.parent { window = parent }
      pressed?(window?.windowNumber ?? 0)
    }
    return nil
  }
}

@_cdecl("savannah_terminal_view")
public func savannahTerminalView() -> UnsafeMutableRawPointer? {
  SavannahTerminal.shared.start()
  return Unmanaged.passUnretained(SavannahTerminal.shared).toOpaque()
}

/// 0 ends it, 1 picks an agent, 2 starts that one anew, 3 is the panel's colour,
/// 4 unloads an agent, 5 quits its session, and 6 sets the toolbar height in hundredths of a point.
@_cdecl("savannah_terminal_do")
public func savannahTerminalDo(_ what: Int32, _ first: Int32, _ second: Int32) {
  let terminal = SavannahTerminal.shared
  switch what {
  case 0: terminal.stop()
  case 1: terminal.say("pick \(first)")
  case 2: terminal.say("again")
  case 3: terminal.dress("look \(first) \(second)")
  case 4: terminal.say("unload \(first)")
  case 5: terminal.say("quit \(first)")
  case 6: terminal.toolbarHeight = CGFloat(first) / 100
  default: break
  }
}

final class SavannahTerminal: NSView, NSTextInputClient {
  static let shared = SavannahTerminal(frame: .zero)

  var toolbarHeight: CGFloat = 0 {
    didSet {
      guard toolbarHeight != oldValue else { return }
      needsLayout = true
      window?.invalidateCursorRects(for: self)
    }
  }

  private var running: Process?
  private var pipe: FileHandle?
  private let writing = DispatchQueue(label: "savannah.terminal")
  private var picture: CALayer?
  private var look = "", said: [String: String] = [:]
  private var pointer = NSCursor.arrow
  private var caret = NSRect(x: 0, y: 0, width: 0, height: 16)
  private var marked = ""
  /// What the input method made of the key being pressed.
  private var typed: [String]?

  // MARK: The program

  func start() {
    guard running == nil else { return }
    let process = Process(), input = Pipe(), output = Pipe()
    process.executableURL = URL(fileURLWithPath: program)
    let own = ProcessInfo.processInfo.environment
    var environment = ["PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "ARDIA_DATA_DIR": folder]
    for name in ["HOME", "USER", "LOGNAME", "SHELL", "TMPDIR", "LANG", "LC_ALL"] { environment[name] = own[name] }
    process.environment = environment
    process.currentDirectoryURL = URL(fileURLWithPath: "/")
    (process.standardInput, process.standardOutput, process.standardError) = (input, output, FileHandle.nullDevice)
    guard (try? process.run()) != nil else { return }
    // A write to one that has just ended is an error and not the browser's end.
    _ = fcntl(input.fileHandleForWriting.fileDescriptor, F_SETNOSIGPIPE, 1)
    (running, pipe, said) = (process, input.fileHandleForWriting, [:])
    let reading = output.fileHandleForReading
    Thread.detachNewThread { [weak self] in
      var rest = Data()
      while case let data = reading.availableData, !data.isEmpty {
        rest.append(data)
        while let end = rest.firstIndex(of: 10) {
          let line = String(decoding: rest[rest.startIndex..<end], as: UTF8.self)
          rest = Data(rest[(end + 1)...])
          DispatchQueue.main.async { if self?.running === process { self?.hear(line) } }
        }
        if rest.count > 200 { rest = Data() }
      }
      DispatchQueue.main.async { if self?.running === process { self?.stop() } }
    }
    say(look)
    layout()
    tell()
  }

  func stop() {
    guard running != nil else { return }
    // It ends by itself when nobody is at the other end.
    let old = pipe
    writing.async { try? old?.close() }
    (running, pipe) = (nil, nil)
    picture?.removeFromSuperlayer()
    picture = nil
    changed?(-1, 0, 0, -1)
  }

  /// Not on the main thread: a terminal that hangs must not hang the browser.
  func say(_ line: String) {
    guard let pipe, !line.isEmpty else { return }
    let data = Data((line + "\n").utf8)
    writing.async { try? pipe.write(contentsOf: data) }
  }

  /// Something that stays so until it is said again.
  private func keep(_ name: String, _ value: String) {
    guard said[name] != value else { return }
    said[name] = value
    say("\(name) \(value)")
  }

  func dress(_ line: String) {
    guard line != look else { return }
    look = line
    say(line)
  }

  private func hear(_ line: String) {
    let words = line.split(separator: " ")
    // The picture's number takes all 32 bits, more than an Int32 holds.
    if words.count == 2, words[0] == "picture", let id = UInt32(words[1]) { return show(id) }
    let numbers = words.dropFirst().compactMap { Int32($0) }
    switch (words.first, numbers.count) {
    case ("agents", 4): changed?(numbers[0], numbers[1], numbers[2], numbers[3])
    case ("cursor", 1):
      pointer = [NSCursor.arrow, .iBeam, .pointingHand][min(max(Int(numbers[0]), 0), 2)]
      window?.invalidateCursorRects(for: self)
    case ("caret", 3):
      caret = NSRect(x: Double(numbers[0]), y: Double(numbers[1] - numbers[2]), width: 0, height: Double(numbers[2]))
      inputContext?.invalidateCharacterCoordinates()
    default: break
    }
  }

  private func show(_ id: UInt32) {
    picture?.removeFromSuperlayer()
    guard let host = (NSClassFromString("CALayerHost") as? CALayer.Type)?.init() else { return }
    wantsLayer = true
    host.setValue(id, forKey: "contextId")
    host.anchorPoint = .zero
    layer?.addSublayer(host)
    picture = host
    layout()
  }

  // MARK: Size and focus

  override var isFlipped: Bool { true }
  override var acceptsFirstResponder: Bool { true }
  override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
  private var body: NSRect {
    NSRect(x: 0, y: toolbarHeight, width: bounds.width, height: max(0, bounds.height - toolbarHeight))
  }

  override func resetCursorRects() { addCursorRect(body, cursor: pointer) }

  override func layout() {
    super.layout()
    if let picture, let layer {
      let position = CGPoint(x: 0, y: layer.isGeometryFlipped ? toolbarHeight : 0)
      if picture.position != position {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        picture.position = position
        CATransaction.commit()
      }
    }
    let scale = window?.backingScaleFactor ?? 2
    let (width, height) = (Int(body.width * scale), Int(body.height * scale))
    if width > 0, height > 0 { keep("size", "\(width) \(height) \(Int(scale))") }
  }

  override func setFrameSize(_ size: NSSize) {
    super.setFrameSize(size)
    layout()
  }

  override func viewDidChangeBackingProperties() {
    super.viewDidChangeBackingProperties()
    layout()
  }

  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    let center = NotificationCenter.default
    center.removeObserver(self)
    if let window {
      for name in [NSWindow.didBecomeKeyNotification, NSWindow.didResignKeyNotification, NSWindow.didChangeOcclusionStateNotification] {
        center.addObserver(self, selector: #selector(tell), name: name, object: window)
      }
      if trackingAreas.isEmpty {
        addTrackingArea(
          NSTrackingArea(rect: .zero, options: [.mouseMoved, .inVisibleRect, .activeInKeyWindow], owner: self))
      }
    }
    layout()
    tell()
  }

  override func viewDidHide() { tell() }
  override func viewDidUnhide() { tell() }

  /// Hidden, it goes on running and stops drawing.
  @objc private func tell() {
    let seen = window?.occlusionState.contains(.visible) == true && !isHiddenOrHasHiddenAncestor
    keep("show", seen ? "1" : "0")
    keep("focus", seen && window?.isKeyWindow == true && window?.firstResponder === self ? "1" : "0")
  }

  override func becomeFirstResponder() -> Bool {
    DispatchQueue.main.async { self.tell() }
    return true
  }

  override func resignFirstResponder() -> Bool {
    unmarkText()
    DispatchQueue.main.async { self.tell() }
    return true
  }

  // MARK: Mouse

  private func move(_ event: NSEvent) {
    let at = convert(event.locationInWindow, from: nil)
    say("mouse \(Int(at.x * 100)) \(Int((at.y - toolbarHeight) * 100)) \(mods(event.modifierFlags))")
  }

  private func press(_ down: Bool, _ button: Int, _ event: NSEvent) {
    guard byTheUser(event) else { return }
    move(event)
    say("button \(down ? 1 : 0) \(button) \(mods(event.modifierFlags))")
  }

  override func mouseDown(with event: NSEvent) {
    window?.makeFirstResponder(self)
    press(true, 1, event)
  }
  override func mouseUp(with event: NSEvent) { press(false, 1, event) }
  /// The agent's own menu, and not the agent's to have.
  override func rightMouseDown(with event: NSEvent) { asked?() }
  override func mouseMoved(with event: NSEvent) { move(event) }
  override func mouseDragged(with event: NSEvent) { move(event) }

  override func scrollWheel(with event: NSEvent) {
    let exact = event.hasPreciseScrollingDeltas
    let phases: [NSEvent.Phase] = [[], .began, .stationary, .changed, .ended, .cancelled, .mayBegin]
    let phase = phases.firstIndex(of: event.momentumPhase) ?? 0
    let faster = exact ? 200.0 : 100.0
    say("wheel \(Int(event.scrollingDeltaX * faster)) \(Int(event.scrollingDeltaY * faster)) \((exact ? 1 : 0) | phase << 1)")
  }

  // MARK: Keys, as Ghostty's own app takes them

  private static let sides: [(UInt, Int)] = [(0x04, 6), (0x2000, 7), (0x40, 8), (0x10, 9)]

  private func mods(_ flags: NSEvent.ModifierFlags) -> Int {
    let kinds: [NSEvent.ModifierFlags] = [.shift, .control, .option, .command, .capsLock]
    var mods = kinds.enumerated().reduce(0) { $0 | (flags.contains($1.element) ? 1 << $1.offset : 0) }
    for (mask, bit) in Self.sides where flags.rawValue & mask != 0 { mods |= 1 << bit }
    return mods
  }

  private func hex(_ text: String?) -> String {
    guard let text, !text.isEmpty else { return "-" }
    return text.utf8.prefix(4096).map { String(format: "%02x", $0) }.joined()
  }

  private func send(_ action: Int, _ event: NSEvent, text: String? = nil, composing: Bool = false) {
    let flags = event.modifierFlags
    let plain = event.type == .flagsChanged ? 0 : event.characters(byApplyingModifiers: [])?.unicodeScalars.first?.value ?? 0
    let made = text?.utf8.first.map { $0 >= 0x20 } == true ? text : nil
    say(
      "key \(action) \(mods(flags)) \(mods(flags.subtracting([.control, .command]))) \(event.keyCode) \(plain) \(composing ? 1 : 0) \(hex(made))")
  }

  /// A key's own text. Ghostty makes control characters itself, and keys like F1 have none.
  private func text(of event: NSEvent) -> String? {
    guard let text = event.characters, text.unicodeScalars.count == 1, let one = text.unicodeScalars.first
    else { return event.characters }
    if one.value < 0x20 { return event.characters(byApplyingModifiers: event.modifierFlags.subtracting(.control)) }
    return (0xF700...0xF8FF).contains(one.value) ? nil : text
  }

  override func keyDown(with event: NSEvent) {
    guard byTheUser(event) else { return }
    let action = event.isARepeat ? 2 : 1
    let wasMarked = !marked.isEmpty
    typed = []
    interpretKeyEvents([event])
    let made = typed ?? []
    typed = nil
    if wasMarked || !marked.isEmpty { say("mark \(hex(marked))") }
    let composing = wasMarked || !marked.isEmpty
    let control = { (text: String?) -> Bool in
      guard composing, let text, text.unicodeScalars.count == 1 else { return false }
      return text.unicodeScalars.first!.value < 0x20
    }
    if made.isEmpty {
      if !control(event.characters) { send(action, event, text: text(of: event), composing: composing) }
    } else {
      for text in made where !control(text) {
        if wasMarked { commit(text) } else { send(action, event, text: text) }
      }
    }
  }

  /// Text an input method finished, which is no key's own.
  private func commit(_ text: String) {
    if !text.isEmpty { say("key 1 0 0 0 0 0 \(hex(text))") }
  }

  override func keyUp(with event: NSEvent) {
    if byTheUser(event) { send(0, event) }
  }

  override func flagsChanged(with event: NSEvent) {
    let keys: [UInt16: (bit: Int, side: UInt)] = [
      0x39: (4, 0), 0x38: (0, 0), 0x3C: (0, 0x04), 0x3B: (1, 0), 0x3E: (1, 0x2000),
      0x3A: (2, 0), 0x3D: (2, 0x40), 0x37: (3, 0), 0x36: (3, 0x10),
    ]
    guard let key = keys[event.keyCode], marked.isEmpty, byTheUser(event) else { return }
    let held = mods(event.modifierFlags) & 1 << key.bit != 0 && (key.side == 0 || event.modifierFlags.rawValue & key.side != 0)
    send(held ? 1 : 0, event)
  }

  /// The keys with ⌘ that are the terminal's: copy, paste, all, clear, the size of
  /// the words, and moving in a line. The others stay the browser's.
  private static let own: Set<UInt16> = [8, 9, 0, 40, 24, 27, 29, 69, 78, 123, 124, 51]

  override func performKeyEquivalent(with event: NSEvent) -> Bool {
    guard event.type == .keyDown, window?.firstResponder === self else { return false }
    let held = event.modifierFlags.intersection([.command, .control, .option, .shift])
    let control = held.contains(.control) && !held.contains(.command) && event.keyCode != 48
    guard control || (held.subtracting(.shift) == .command && Self.own.contains(event.keyCode)) else { return false }
    keyDown(with: event)
    return true
  }

  override func doCommand(by selector: Selector) {}

  // MARK: Input methods

  private func plain(_ string: Any) -> String { (string as? NSAttributedString)?.string ?? string as? String ?? "" }

  func insertText(_ string: Any, replacementRange: NSRange) {
    guard let event = NSApp.currentEvent, event.type != .keyDown || byTheUser(event) else { return }
    unmarkText()
    if typed != nil { typed?.append(plain(string)) } else { commit(plain(string)) }
  }

  func setMarkedText(_ string: Any, selectedRange: NSRange, replacementRange: NSRange) {
    marked = plain(string)
    if typed == nil { say("mark \(hex(marked))") }
  }

  func unmarkText() {
    guard !marked.isEmpty else { return }
    marked = ""
    say("mark -")
  }

  func hasMarkedText() -> Bool { !marked.isEmpty }
  func markedRange() -> NSRange {
    marked.isEmpty ? NSRange(location: NSNotFound, length: 0) : NSRange(location: 0, length: marked.utf16.count)
  }
  func selectedRange() -> NSRange { NSRange(location: 0, length: 0) }
  func validAttributesForMarkedText() -> [NSAttributedString.Key] { [] }
  func attributedSubstring(forProposedRange range: NSRange, actualRange: NSRangePointer?) -> NSAttributedString? { nil }
  func characterIndex(for point: NSPoint) -> Int { 0 }
  func firstRect(forCharacterRange range: NSRange, actualRange: NSRangePointer?) -> NSRect {
    window?.convertToScreen(convert(caret.offsetBy(dx: 0, dy: toolbarHeight), to: nil)) ?? .zero
  }
}
