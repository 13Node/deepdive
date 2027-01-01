// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import ApplicationServices
import ScreenCaptureKit

enum MacDesktop {
    struct Failure: LocalizedError {
        let local: String
        let cause: String?
        init(_ local: String, cause: String? = nil) { self.local = local; self.cause = cause }
        var errorDescription: String? { cause.map { "\(local) \($0)" } ?? local }
    }

    struct Snapshot {
        let id: CGWindowID
        let owner: pid_t
        let title: String
        let frame: CGRect
        let image: CGImage

        var encoded: String? {
            NSBitmapImageRep(cgImage: image)
                .representation(using: .jpeg, properties: [.compressionFactor: 0.75])?
                .base64EncodedString()
        }
    }

    struct Action: Decodable {
        let kind: String
        let x: Int?
        let y: Int?
        let amount: Int?
        let text: String?

        var point: CGPoint? {
            guard let x, let y, (0...999).contains(x), (0...999).contains(y) else { return nil }
            return CGPoint(x: Double(x) / 1000, y: Double(y) / 1000)
        }

        func description(_ strings: InterfaceLanguage) -> String {
            switch kind {
            case "click":
                guard let point else { return strings.t("Acción inválida") }
                return String(format: strings.t("Clic al %d %% del ancho y %d %% del alto de esta ventana."),
                              Int(point.x * 100), Int(point.y * 100))
            case "scroll":
                return strings.t((amount ?? 0) > 0 ? "Desplazar hacia abajo en esta ventana." : "Desplazar hacia arriba en esta ventana.")
            case "type":
                return strings.t("Escribir en el campo activo:") + " " + (text ?? "")
            default:
                return strings.t("Acción inválida")
            }
        }
    }

    @MainActor
    static func capture(owner: pid_t, preferredID: CGWindowID? = nil, language: InterfaceLanguage) async throws -> Snapshot {
        guard CGPreflightScreenCaptureAccess() else {
            throw Failure(language.t("macOS no permite capturar la pantalla a esta instancia de Deepdive."))
        }
        let content: SCShareableContent
        do {
            content = try await SCShareableContent.excludingDesktopWindows(true, onScreenWindowsOnly: true)
        } catch {
            throw Failure(language.t("macOS no permitió listar las ventanas."), cause: error.localizedDescription)
        }
        try Task.checkCancellation()
        let windows = content.windows.filter {
            $0.owningApplication?.processID == owner && $0.isOnScreen &&
            $0.windowLayer == 0 && $0.frame.width >= 60 && $0.frame.height >= 60
        }
        let ids = (CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID)
                   as? [[String: Any]] ?? []).compactMap { ($0[kCGWindowNumber as String] as? NSNumber)?.uint32Value }
        let window: SCWindow?
        if let preferredID {
            window = windows.first { $0.windowID == preferredID }
        } else {
            window = ids.lazy.compactMap { id in windows.first { $0.windowID == id } }.first ?? windows.first
        }
        guard let window else { throw Failure(language.t("No encontré una ventana visible de la aplicación seleccionada.")) }
        let ratio = min(1, 1200 / max(window.frame.width, window.frame.height))
        let config = SCStreamConfiguration()
        config.width = max(2, Int(window.frame.width * ratio))
        config.height = max(2, Int(window.frame.height * ratio))
        config.showsCursor = false
        config.ignoreShadowsSingleWindow = true
        let image: CGImage
        do {
            image = try await SCScreenshotManager.captureImage(
                contentFilter: SCContentFilter(desktopIndependentWindow: window), configuration: config
            )
        } catch {
            throw Failure(language.t("macOS no permitió capturar la ventana."), cause: error.localizedDescription)
        }
        try Task.checkCancellation()
        return Snapshot(id: window.windowID, owner: owner,
                        title: window.title?.trimmingCharacters(in: .whitespacesAndNewlines) ?? "",
                        frame: window.frame, image: image)
    }

    @MainActor
    static func perform(_ action: Action, snapshot: Snapshot, language: InterfaceLanguage) async throws {
        guard AXIsProcessTrusted() else { throw Failure(language.t("Activa Accesibilidad para ejecutar la acción.")) }
        let deadline = ContinuousClock.now + .milliseconds(1500)
        while NSWorkspace.shared.frontmostApplication?.processIdentifier != snapshot.owner {
            guard ContinuousClock.now < deadline else {
                throw Failure(language.t("La aplicación o ventana activa cambió. Vuelve a pedir la acción."))
            }
            try await Task.sleep(for: .milliseconds(15))
        }
        let fresh = try await capture(owner: snapshot.owner, language: language)
        try Task.checkCancellation()
        guard NSWorkspace.shared.frontmostApplication?.processIdentifier == snapshot.owner,
              fresh.id == snapshot.id, fresh.frame.equalTo(snapshot.frame) else {
            throw Failure(language.t("La aplicación o ventana activa cambió. Vuelve a pedir la acción."))
        }
        let relative = action.point ?? CGPoint(x: 0.5, y: 0.5)
        let old = sample(snapshot.image, near: action.kind == "click" ? relative : nil)
        let now = sample(fresh.image, near: action.kind == "click" ? relative : nil)
        guard let old, let now, old.count == now.count,
              zip(old, now).reduce(0, { $0 + abs(Int($1.0) - Int($1.1)) }) <= 13 * old.count else {
            throw Failure(language.t("La ventana cambió desde la captura. Vuelve a pedir la acción."))
        }
        let point = CGPoint(x: fresh.frame.minX + relative.x * fresh.frame.width,
                            y: fresh.frame.minY + relative.y * fresh.frame.height)
        let invalid = Failure(language.t("Acción inválida"))
        switch action.kind {
        case "click":
            guard action.point != nil,
                  let down = CGEvent(mouseEventSource: nil, mouseType: .leftMouseDown, mouseCursorPosition: point, mouseButton: .left),
                  let up = CGEvent(mouseEventSource: nil, mouseType: .leftMouseUp, mouseCursorPosition: point, mouseButton: .left)
            else { throw invalid }
            down.post(tap: .cghidEventTap)
            up.post(tap: .cghidEventTap)
        case "scroll":
            guard let amount = action.amount, (-6...6).contains(amount), amount != 0,
                  let event = CGEvent(scrollWheelEvent2Source: nil, units: .line, wheelCount: 1,
                                      wheel1: Int32(-amount), wheel2: 0, wheel3: 0)
            else { throw invalid }
            event.location = point
            event.post(tap: .cghidEventTap)
        case "type":
            guard let text = action.text, !text.isEmpty, text.count <= 600,
                  !text.unicodeScalars.contains(where: CharacterSet.controlCharacters.contains) else { throw invalid }
            for scalar in text.unicodeScalars {
                let characters = Array(String(scalar).utf16)
                guard let down = CGEvent(keyboardEventSource: nil, virtualKey: 0, keyDown: true),
                      let up = CGEvent(keyboardEventSource: nil, virtualKey: 0, keyDown: false) else { throw invalid }
                characters.withUnsafeBufferPointer {
                    down.keyboardSetUnicodeString(stringLength: $0.count, unicodeString: $0.baseAddress)
                    up.keyboardSetUnicodeString(stringLength: $0.count, unicodeString: $0.baseAddress)
                }
                down.post(tap: .cghidEventTap)
                up.post(tap: .cghidEventTap)
            }
        default:
            throw invalid
        }
    }

    private static func sample(_ image: CGImage, near point: CGPoint?) -> [UInt8]? {
        let w = CGFloat(image.width), h = CGFloat(image.height)
        let region: CGImage
        if let point {
            let radius = max(2, min(w, h) / 24)
            let rect = CGRect(x: point.x * w - radius, y: point.y * h - radius,
                              width: radius * 2, height: radius * 2)
                .intersection(CGRect(x: 0, y: 0, width: w, height: h))
            guard let crop = image.cropping(to: rect) else { return nil }
            region = crop
        } else {
            region = image
        }
        let count = 32 * 24
        var pixels = [UInt8](repeating: 0, count: count)
        return pixels.withUnsafeMutableBytes { buffer in
            guard let context = CGContext(data: buffer.baseAddress, width: 32, height: 24,
                                          bitsPerComponent: 8, bytesPerRow: 32,
                                          space: CGColorSpaceCreateDeviceGray(), bitmapInfo: 0) else { return nil }
            context.interpolationQuality = .medium
            context.draw(region, in: CGRect(x: 0, y: 0, width: 32, height: 24))
            return [UInt8](buffer)
        }
    }
}
