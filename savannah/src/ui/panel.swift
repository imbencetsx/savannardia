// The small site panel as macOS shows it: what panel.rs asks for, drawn in
// Ardia's own popover, so opening, closing, focus and Escape stay Ardia's.
// Ardia builds this file with its popovers through the link
// crates/ardia-app/swift/popovers/Savannah.swift.

import AppKit
import SwiftUI

struct SavannahPanel {
  static let width: CGFloat = 214

  /// What panel.rs calls the entry that is no extension but the profile's colour.
  static let tint = "savannah-tint"

  let site: SitePanel

  /// Nil unless panel.rs made this body: then Ardia draws its own panel.
  init?(_ site: SitePanel) {
    guard site.body.actions.first?.id == "savannah-bookmark" else { return nil }
    self.site = site
  }

  private var tint: NSColor? {
    guard let hex = site.body.extensions.first(where: { $0.id == Self.tint })?.name,
      let rgb = Int(hex, radix: 16)
    else { return nil }
    let part = { (shift: Int) in CGFloat(rgb >> shift & 0xFF) / 255 }
    return NSColor(srgbRed: part(16), green: part(8), blue: part(0), alpha: 1)
  }

  func makeController(glass: Bool) -> NSViewController {
    let glass = PopoverContent.usesGlass(glass)
    let content = SavannahHost(rootView: SavannahPanelView(site: site, glass: glass))
    content.translatesAutoresizingMaskIntoConstraints = false
    if #available(macOS 13.3, *) { content.safeAreaRegions = [] }
    let size = content.fittingSize
    let view = FilledView(fill: PopoverContent.fill(glass: glass), radius: 0)
    view.translatesAutoresizingMaskIntoConstraints = true
    if #available(macOS 26, *), glass { view.addSubview(SavannahGlass(tint: tint)) }
    view.addSubview(content)
    // The popover's arrow takes the rest of the view.
    let room = view.safeAreaLayoutGuide
    NSLayoutConstraint.activate([
      content.widthAnchor.constraint(equalToConstant: size.width),
      content.heightAnchor.constraint(equalToConstant: size.height),
      content.centerXAnchor.constraint(equalTo: room.centerXAnchor),
      content.topAnchor.constraint(equalTo: room.topAnchor),
    ])
    view.setFrameSize(size)
    let controller = NSViewController()
    controller.view = view
    controller.preferredContentSize = size
    return controller
  }
}

/// Puts the profile's colour in the popover's own pane of Liquid Glass, as
/// Savannah's panel has it. The pane's style stays the Mac's: it sets that
/// again as the popover opens, so another would come and go. Were macOS to
/// build popovers another way, the panel would simply stay without the colour.
@available(macOS 26, *)
private final class SavannahGlass: NSView {
  /// How much smoke, or frost in light mode, the words need to be read over
  /// a page, and how much of it is the profile's colour.
  static let smoke: CGFloat = 0.5
  static let frost: CGFloat = 0.5
  static let colour: CGFloat = 0.25

  private let tint: NSColor?

  init(tint: NSColor?) {
    self.tint = tint
    super.init(frame: .zero)
  }
  required init?(coder: NSCoder) { fatalError() }

  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    dress()
  }

  override func viewDidChangeEffectiveAppearance() {
    super.viewDidChangeEffectiveAppearance()
    dress()
  }

  private func dress() {
    guard let frame = window?.contentView?.superview ?? window?.contentView else { return }
    let panes = ([frame] + frame.subviews).flatMap(\.subviews).compactMap { $0 as? NSGlassEffectView }
    guard let pane = panes.first else { return }
    let dark = effectiveAppearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua
    let base: NSColor = dark ? .black : .white
    pane.tintColor = (tint.flatMap { base.blended(withFraction: Self.colour, of: $0) } ?? base)
      .withAlphaComponent(dark ? Self.smoke : Self.frost)
  }
}

/// Finds the extension under a right click, which SwiftUI has no press for.
private final class SavannahHost: NSHostingView<SavannahPanelView> {
  override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

  override func rightMouseDown(with event: NSEvent) {
    guard let spot = spots(in: self).first(where: { $0.contains(event) }) else {
      return super.rightMouseDown(with: event)
    }
    spot.secondary()
  }

  override func mouseDown(with event: NSEvent) {
    if event.modifierFlags.contains(.control) { return rightMouseDown(with: event) }
    super.mouseDown(with: event)
  }

  private func spots(in view: NSView) -> [SavannahSpot.Place] {
    view.subviews.flatMap { ($0 as? SavannahSpot.Place).map { [$0] } ?? spots(in: $0) }
  }
}

/// Where an extension's tile is: its popup hangs from there.
private struct SavannahSpot: NSViewRepresentable {
  final class Holder { weak var view: NSView? }

  final class Place: NSView {
    var secondary: () -> Void = {}
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    func contains(_ event: NSEvent) -> Bool {
      bounds.contains(convert(event.locationInWindow, from: nil))
    }
  }

  let holder: Holder
  let secondary: () -> Void

  func makeNSView(context: Context) -> Place {
    let place = Place()
    holder.view = place
    place.secondary = secondary
    return place
  }

  func updateNSView(_ place: Place, context: Context) {
    holder.view = place
    place.secondary = secondary
  }
}

private struct SavannahPanelView: View {
  let site: SitePanel
  let glass: Bool
  private static let gap: CGFloat = 6

  private var isWeb: Bool { site.body.rows != nil }

  var body: some View {
    VStack(alignment: .leading, spacing: 10) {
      if #available(macOS 26, *), glass {
        GlassEffectContainer(spacing: 0) { tiles }
      } else {
        tiles
      }
      if let rows = site.body.rows, !rows.isEmpty { settings(rows) }
      foot
    }
    .padding(9)
    .frame(width: SavannahPanel.width)
  }

  private var tiles: some View {
    VStack(alignment: .leading, spacing: 10) {
      HStack(spacing: Self.gap) {
        ForEach(site.body.actions, id: \.id) { action in
          SavannahTile(on: action.on, help: action.title, style: site.style, glass: glass) {
            site.press(action.id)
          } label: {
            SavannahSymbol(name: action.symbol)
          }
          .disabled(action.id.hasSuffix("-unavailable"))
        }
      }
      VStack(alignment: .leading, spacing: 4) {
        heading("Extensions")
        LazyVGrid(
          columns: Array(repeating: GridItem(.flexible(), spacing: Self.gap), count: 4),
          spacing: Self.gap
        ) {
          ForEach(site.body.extensions.filter { $0.id != SavannahPanel.tint }, id: \.id) {
            extensionTile($0)
          }
        }
      }
    }
  }

  private func extensionTile(_ item: SiteExtension) -> some View {
    let holder = SavannahSpot.Holder()
    return SavannahTile(on: false, help: item.name, style: site.style, glass: glass) {
      if let tile = holder.view { site.pressExtension(item.id, tile) } else { site.press(item.id) }
    } label: {
      if let icon = decodedImage(item.icon) {
        Image(nsImage: icon).resizable().interpolation(.high).scaledToFit()
          .frame(width: 15, height: 15)
      } else {
        SavannahSymbol(name: item.symbol)
      }
    }
    .background(SavannahSpot(holder: holder) { site.secondary(item.id) })
    .accessibilityAction(named: "Extension Menu") { site.secondary(item.id) }
  }

  private func settings(_ rows: [SiteRow]) -> some View {
    VStack(alignment: .leading, spacing: 4) {
      heading("Settings")
      VStack(spacing: 2) {
        ForEach(rows, id: \.id) { row in
          SavannahLine(row: row, style: site.style) { site.press(row.id) }
            .disabled(!row.clickable)
        }
      }
    }
  }

  private var foot: some View {
    HStack(spacing: Self.gap) {
      if isWeb {
        let chip = site.body.chip
        SavannahPill(help: "Connection Details", style: site.style) { site.press(chip.id) } label: {
          HStack(spacing: 6) {
            Image(systemName: connection.symbol).font(.system(size: 11, weight: .semibold))
            Text(connection.title).font(.system(size: 11, weight: .medium))
          }
          .foregroundColor(connection.color)
          .padding(.horizontal, 8)
        }
        .accessibilityLabel("\(connection.title): Connection Details")
      }
      Spacer(minLength: 0)
      SavannahPill(help: "All Site Controls", style: site.style) { site.press("savannah-all") } label: {
        Image(systemName: "ellipsis").font(.system(size: 11, weight: .semibold))
          .frame(width: 24)
      }
      .accessibilityLabel("All Site Controls")
    }
  }

  private var connection: (symbol: String, title: String, color: Color) {
    let chip = site.body.chip
    if chip.tone != "normal" { return ("lock.open", "Not Secure", .red) }
    if chip.symbol == "lock.fill" { return ("lock.fill", "Secure", .primary) }
    return ("lock", "Connection", .secondary)
  }

  private func heading(_ text: String) -> some View {
    Text(text).font(.system(size: 11.5, weight: .semibold)).padding(.leading, 2)
      .accessibilityAddTraits(.isHeader)
  }
}

private struct SavannahSymbol: View {
  let name: String
  var body: some View {
    Image(systemName: name).font(.system(size: 13, weight: .medium)).foregroundColor(.primary)
  }
}

private struct SavannahTile<Label: View>: View {
  let on: Bool
  let help: String
  let style: PopoverStyle
  let glass: Bool
  let action: () -> Void
  @ViewBuilder let label: () -> Label
  @State private var hovering = false
  @Environment(\.isEnabled) private var enabled
  @Environment(\.colorScheme) private var scheme
  @Environment(\.colorSchemeContrast) private var contrast
  private let shape = RoundedRectangle(cornerRadius: 8, style: .continuous)

  var body: some View {
    Button(action: action) {
      surface.contentShape(shape)
    }
    .buttonStyle(.plain)
    .opacity(enabled ? 1 : 0.4)
    .onHover { hovering = $0 }
    .help(help)
    .accessibilityLabel(help)
    .accessibilityAddTraits(on ? .isSelected : [])
  }

  @ViewBuilder private var surface: some View {
    // The ring is part of what the glass holds: laid over it, glass hides it.
    let mark = label().frame(maxWidth: .infinity).frame(height: 30)
      .overlay {
        if on {
          shape.strokeBorder(Color.accentColor, lineWidth: 1)
        } else if contrast == .increased {
          shape.strokeBorder(Color.primary.opacity(0.5), lineWidth: 1)
        }
      }
    if #available(macOS 26, *), glass {
      let kind: Glass = scheme == .dark ? .clear : .regular
      let tint = scheme == .dark ? Color.black.opacity(hovering ? 0.16 : 0.28) : Color.black.opacity(hovering ? 0.12 : 0.05)
      mark.glassEffect(kind.tint(tint).interactive(), in: shape)
    } else {
      mark.background(Color(nsColor: hovering ? style.tileHover.color : style.tileFill.color), in: shape)
    }
  }
}

private struct SavannahPill<Label: View>: View {
  let help: String
  let style: PopoverStyle
  let action: () -> Void
  @ViewBuilder let label: () -> Label
  @State private var hovering = false

  var body: some View {
    Button(action: action) {
      label()
        .frame(height: 24)
        .background(Capsule().fill(Color(nsColor: hovering ? style.tileHover.color : style.tileFill.color)))
        .contentShape(Capsule())
    }
    .buttonStyle(.plain)
    .onHover { hovering = $0 }
    .help(help)
  }
}

private struct SavannahLine: View {
  let row: SiteRow
  let style: PopoverStyle
  let flip: () -> Void
  @State private var hovering = false

  var body: some View {
    Button(action: flip) {
      HStack(spacing: 8) {
        Image(systemName: row.symbol)
          .font(.system(size: 11, weight: .medium))
          .foregroundColor(row.on ? Color(nsColor: .windowBackgroundColor) : .primary)
          .frame(width: 23, height: 23)
          .background(Circle().fill(Color.primary.opacity(row.on ? 0.85 : 0.1)))
        VStack(alignment: .leading, spacing: 1) {
          Text(row.title).font(.system(size: 11.5, weight: .medium))
          Text(row.value).font(.system(size: 10.5)).foregroundColor(.primary.opacity(0.7))
        }
        .lineLimit(1)
        Spacer(minLength: 0)
      }
      .padding(.horizontal, 4)
      .padding(.vertical, 3)
      .background(
        RoundedRectangle(cornerRadius: 10, style: .continuous)
          .fill(hovering ? Color(nsColor: style.rowHover.color) : .clear))
      .contentShape(Rectangle())
    }
    .buttonStyle(.plain)
    .onHover { hovering = $0 }
    .accessibilityLabel(row.title)
    .accessibilityValue(row.value)
  }
}
