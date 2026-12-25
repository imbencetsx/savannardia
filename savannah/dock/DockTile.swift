import AppKit
import CoreServices

/// The Dock keeps its own copy of a pinned app's icon and doesn't look again when the
/// icon saved on the app changes. The Dock runs this while the app is closed: it shows
/// the saved icon, and shows it again whenever it is written.
@objc(SavannahDockTile)
final class SavannahDockTile: NSObject, NSDockTilePlugIn {
  private var tile: NSDockTile?
  private var stream: FSEventStreamRef?

  // [savannardia].app/Contents/PlugIns/DockTile.plugin
  private let app = Bundle(for: SavannahDockTile.self).bundleURL.resolvingSymlinksInPath()
    .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()

  func setDockTile(_ tile: NSDockTile?) {
    stop()
    self.tile = tile
    guard tile != nil else { return }
    watch()
    show()
  }

  deinit { stop() }

  private func show() {
    guard let tile else { return }
    if let icon = Self.savedIcon(on: app) {
      let view = NSImageView(frame: NSRect(origin: .zero, size: tile.size))
      view.image = icon
      view.imageScaling = .scaleProportionallyUpOrDown
      tile.contentView = view
    } else {
      tile.contentView = nil
    }
    tile.display()
  }

  /// Read from the file itself, since the system's icon cache can be as old as the Dock's.
  /// A resource fork starts with where its data is; an icon is the only thing in this one.
  static func savedIcon(on app: URL) -> NSImage? {
    guard let fork = try? Data(contentsOf: URL(fileURLWithPath: app.path + "/Icon\r/..namedfork/rsrc")) else { return nil }
    func number(at offset: Int) -> Int? {
      guard offset >= 0, offset + 4 <= fork.count else { return nil }
      return fork[offset..<offset + 4].reduce(0) { $0 << 8 | Int($1) }
    }
    guard let start = number(at: 0), let length = number(at: start), start + 4 + length <= fork.count else { return nil }
    let icon = fork.subdata(in: start + 4..<start + 4 + length)
    guard icon.starts(with: Data("icns".utf8)), let image = NSImage(data: icon), image.isValid else { return nil }
    return image
  }

  private func watch() {
    var context = FSEventStreamContext(version: 0, info: Unmanaged.passUnretained(self).toOpaque(), retain: nil, release: nil, copyDescription: nil)
    let changed: FSEventStreamCallback = { _, info, _, _, _, _ in
      guard let info else { return }
      Unmanaged<SavannahDockTile>.fromOpaque(info).takeUnretainedValue().show()
    }
    let flags = kFSEventStreamCreateFlagFileEvents | kFSEventStreamCreateFlagWatchRoot
    guard let made = FSEventStreamCreate(nil, changed, &context, [app.path] as CFArray, FSEventStreamEventId(kFSEventStreamEventIdSinceNow), 0.3, FSEventStreamCreateFlags(flags)) else { return }
    FSEventStreamSetDispatchQueue(made, .main)
    FSEventStreamStart(made)
    stream = made
  }

  private func stop() {
    guard let stream else { return }
    FSEventStreamStop(stream)
    FSEventStreamInvalidate(stream)
    FSEventStreamRelease(stream)
    self.stream = nil
  }
}
