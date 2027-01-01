// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import ApplicationServices
import SwiftUI

@main
struct DeepdiveApp {
    @MainActor static func main() {
        signal(SIGPIPE, SIG_IGN)
        let application = NSApplication.shared
        let delegate = DesktopDelegate()
        application.setActivationPolicy(.accessory)
        application.delegate = delegate
        withExtendedLifetime(delegate) { application.run() }
    }
}

@MainActor
final class DesktopDelegate: NSObject, NSApplicationDelegate {
    fileprivate static let showsSettingsKey = "DeepdiveShowsSettings"
    private let statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
    private let panel = MenuPanel()
    private var contentHeight: CGFloat = 320
    private var target: NSRunningApplication?
    private var requestTarget: NSRunningApplication?
    private let dictation = Dictation(environment: DesktopDelegate.environmentFile())
    private let engine = Engine(
        executable: Bundle.main.bundleURL.appendingPathComponent("Contents/Helpers/deepdive-engine"),
        profile: Bundle.main.resourceURL!.appendingPathComponent("config.toml"),
        environment: DesktopDelegate.environmentFile()
    )

    private static func environmentFile() -> URL? {
        let files = FileManager.default
        let home = files.homeDirectoryForCurrentUser.appendingPathComponent(".config/deepdive/.env")
        let build = Bundle.main.bundleURL.deletingLastPathComponent()
        let local = build.deletingLastPathComponent().appendingPathComponent(".env")
        if build.lastPathComponent == "build", files.isReadableFile(atPath: local.path) { return local }
        return files.isReadableFile(atPath: home.path) ? home : nil
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        if let button = statusItem.button {
            button.image = menuBarIcon()
            button.toolTip = "Deepdive"
            button.target = self
            button.action = #selector(statusItemClicked)
            button.sendAction(on: [.leftMouseUp, .rightMouseUp])
        }
        let content = DeskPanel(
            engine: engine, dictation: dictation,
            submit: { [weak self] text, language, inspection, connection in self?.submit(text, language: language, inspection: inspection, connection: connection) },
            approve: { [weak self] in self?.approve() },
            selectFirefox: { [weak self] in self?.selectFirefox() },
            close: { [weak self] in self?.hidePanel() }
        )
        .fixedSize(horizontal: false, vertical: true)
        .onGeometryChange(for: CGFloat.self) { ceil($0.size.height) } action: { [weak self] height in
            // Resize after SwiftUI finishes laying out the current frame.
            DispatchQueue.main.async {
                guard let self, height > 0, self.contentHeight != height else { return }
                self.contentHeight = height
                self.placePanel(height: height)
            }
        }
        // AppKit sizes the viewport. Only the inner content determines the desired height.
        let host = NSHostingView(rootView: ScrollView(.vertical) {
            content
        }
        .scrollBounceBehavior(.basedOnSize)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 19, style: .continuous))
        .clipShape(RoundedRectangle(cornerRadius: 19, style: .continuous)))
        host.sizingOptions = []
        panel.contentView = host
        DispatchQueue.main.async { [weak self] in self?.showPanel() }
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        showPanel()
        return false
    }

    private func menuBarIcon() -> NSImage {
        let icon = NSImage(size: NSSize(width: 18, height: 18), flipped: false) { _ in
            NSColor.black.setStroke()
            let path = NSBezierPath()
            path.lineWidth = 2
            path.lineCapStyle = .round
            path.lineJoinStyle = .round
            for top in [14.0, 9.0] {
                path.move(to: NSPoint(x: 3, y: top))
                path.line(to: NSPoint(x: 9, y: top - 4.5))
                path.line(to: NSPoint(x: 15, y: top))
            }
            path.stroke()
            return true
        }
        icon.isTemplate = true
        icon.accessibilityDescription = "Deepdive"
        return icon
    }

    @objc private func statusItemClicked() {
        if NSApp.currentEvent?.type == .rightMouseUp, let button = statusItem.button {
            let menu = NSMenu()
            let language = InterfaceLanguage.selected
            let open = menu.addItem(withTitle: language.t("Abrir Deepdive"), action: #selector(showPanel), keyEquivalent: "")
            open.target = self
            menu.addItem(withTitle: language.t("Ajustes"), action: #selector(openSettingsPanel), keyEquivalent: ",")
                .target = self
            menu.addItem(withTitle: language.t("Salir de Deepdive"), action: #selector(NSApplication.terminate(_:)), keyEquivalent: "")
                .target = NSApp
            let y = button.isFlipped ? button.bounds.maxY : button.bounds.minY
            menu.popUp(positioning: nil, at: NSPoint(x: button.bounds.minX, y: y), in: button)
            return
        }
        // Let AppKit finish tracking the menu-bar click before making the panel key.
        DispatchQueue.main.async { [weak self] in self?.showPanel() }
    }

    @objc private func openSettingsPanel() {
        UserDefaults.standard.set(true, forKey: Self.showsSettingsKey)
        showPanel()
    }

    @objc private func showPanel() {
        if !engine.active, let front = NSWorkspace.shared.frontmostApplication,
           front.processIdentifier != ProcessInfo.processInfo.processIdentifier,
           front.activationPolicy == .regular {
            setTarget(front)
        }
        guard placePanel(height: contentHeight) else { return }
        // shortcut: plain activate() is ignored while another app is frontmost; deprecated but the only forcing call.
        NSApp.activate(ignoringOtherApps: true)
        panel.makeKeyAndOrderFront(nil)
    }

    @discardableResult
    private func placePanel(height: CGFloat) -> Bool {
        let visible: CGRect
        let anchor: CGRect
        if let button = statusItem.button, let window = button.window, let screen = window.screen {
            visible = screen.visibleFrame
            anchor = window.convertToScreen(button.convert(button.bounds, to: nil))
        } else {
            // Launch Services can open the app before the status item has a window.
            let mouse = NSEvent.mouseLocation
            guard let screen = NSScreen.screens.first(where: { $0.frame.contains(mouse) }) ?? NSScreen.main else {
                return false
            }
            visible = screen.visibleFrame
            anchor = CGRect(x: visible.maxX - MenuPanel.width / 2, y: visible.maxY, width: 0, height: 0)
        }
        let frame = MenuPanel.position(anchor: anchor, visible: visible, contentHeight: height)
        if panel.frame != frame {
            panel.setFrame(frame, display: panel.isVisible)
        }
        return true
    }

    private func hidePanel() {
        panel.orderOut(nil)
        dictation.finishRecording()
    }

    func applicationDidResignActive(_ notification: Notification) {
        DispatchQueue.main.async { [weak self] in
            guard let self, !NSApp.isActive, !self.engine.active, !self.dictation.busy else { return }
            self.hidePanel()
        }
    }

    private func setTarget(_ app: NSRunningApplication) {
        target = app
        engine.setTarget(app.localizedName ?? app.bundleIdentifier ?? "")
    }

    private func selectFirefox() {
        guard let firefox = NSRunningApplication.runningApplications(withBundleIdentifier: "org.mozilla.firefox").first else {
            return
        }
        setTarget(firefox)
    }

    private func submit(_ text: String, language: InterfaceLanguage, inspection: Bool, connection: ModelConnection) {
        requestTarget = target
        engine.run(text, owner: requestTarget?.processIdentifier, language: language, inspection: inspection, connection: connection)
    }

    private func approve() {
        hidePanel()
        if let requestTarget, !requestTarget.isTerminated { requestTarget.activate() }
        engine.approve { [weak self] in self?.showPanel() }
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        dictation.cancel()
        guard engine.active else { return .terminateNow }
        engine.stop()
        Task { @MainActor in
            while engine.active { try? await Task.sleep(for: .milliseconds(100)) }
            sender.reply(toApplicationShouldTerminate: true)
        }
        return .terminateLater
    }
}

@MainActor
final class MenuPanel: NSPanel {
    static let width: CGFloat = 460

    init() {
        super.init(contentRect: NSRect(x: 0, y: 0, width: Self.width, height: 190),
                   styleMask: [.borderless], backing: .buffered, defer: true)
        backgroundColor = .clear
        isOpaque = false
        hasShadow = true
        level = .popUpMenu
        isReleasedWhenClosed = false
        collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
    }

    override var canBecomeKey: Bool { true }

    static func position(anchor: CGRect, visible: CGRect, contentHeight: CGFloat) -> CGRect {
        let gap: CGFloat = 6
        // The status item can still have an offscreen frame during launch.
        let top = visible.maxY - gap
        let height = min(max(contentHeight, 100), max(top - visible.minY - gap, 1))
        let center = (visible.minX...visible.maxX).contains(anchor.midX) ? anchor.midX : visible.maxX - width / 2
        let x = min(max(center - width / 2, visible.minX + gap), visible.maxX - width - gap)
        return CGRect(x: x, y: top - height, width: width, height: height).integral
    }
}

private extension View {
    func panelCard() -> some View {
        let shape = RoundedRectangle(cornerRadius: 14, style: .continuous)
        return padding(12)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(.background.opacity(0.65), in: shape)
            .overlay(shape.strokeBorder(.primary.opacity(0.09)))
    }
}

private struct DeskPanel: View {
    @ObservedObject var engine: Engine
    @ObservedObject var dictation: Dictation
    var submit: (String, InterfaceLanguage, Bool, ModelConnection) -> Void
    var approve: () -> Void
    var selectFirefox: () -> Void
    var close: () -> Void
    @State private var command = ""
    @State private var screen = false
    @State private var accessibility = false
    @AppStorage(DesktopDelegate.showsSettingsKey) private var settings = false
    @AppStorage(InterfaceLanguage.key) private var language = InterfaceLanguage.es
    @FocusState private var inputFocused: Bool

    @State private var provider = ModelProvider.ollama
    @State private var includeLocalWindow = true
    @State private var shareWindow = false
    @State private var openAIKey = ""
    @State private var deepSeekKey = ""
    @AppStorage("DeepdiveDeepSeekModel") private var deepSeekModel = "deepseek-flash"
    @AppStorage("DeepdiveChatGPTModel") private var chatGPTModel = ""
    @State private var claudeKey = ""
    @AppStorage("DeepdiveOllamaModel") private var localModel = ""
    @AppStorage("DeepdiveOpenAIModel") private var openAIModel = "gpt-6.3-astra"
    @AppStorage("DeepdiveClaudeModel") private var claudeModel = "claude-sonnet-5-6"

    private var model: Binding<String> {
        switch provider {
        case .ollama: return $localModel
        case .chatgpt: return $chatGPTModel
        case .deepseek: return $deepSeekModel
        case .openai: return $openAIModel
        case .anthropic: return $claudeModel
        }
    }

    private var credential: (variable: String, key: Binding<String>)? {
        switch provider {
        case .ollama, .chatgpt: return nil
        case .openai: return ("OPENAI_API_KEY", $openAIKey)
        case .anthropic: return ("ANTHROPIC_API_KEY", $claudeKey)
        case .deepseek: return ("DEEPSEEK_API_KEY", $deepSeekKey)
        }
    }

    private var connection: ModelConnection {
        ModelConnection(provider: provider, model: model.wrappedValue, key: credential?.key.wrappedValue ?? "",
                        capture: provider == .ollama ? includeLocalWindow : shareWindow)
    }

    private func account(logout: Bool) {
        shareWindow = false
        engine.run("ChatGPT", owner: nil, language: language, inspection: false,
                   connection: connection, accountLogout: logout)
    }

    private var modelSettings: some View {
        VStack(alignment: .leading, spacing: 10) {
            Picker(language.t("Proveedor"), selection: $provider) {
                ForEach(ModelProvider.allCases, id: \.self) { item in
                    Text(item.name).tag(item)
                }
            }
            .pickerStyle(.menu)
            .onChange(of: provider) { _, _ in shareWindow = false }
            LabeledContent(language.t("Modelo")) {
                TextField(provider == .ollama ? language.t("Automático (.env o perfil)") : provider == .chatgpt ? language.t("Automático según tu plan") : "ID", text: model)
            }
            if provider == .chatgpt {
                HStack {
                    Button(language.t("Continuar con ChatGPT")) { account(logout: false) }
                        .buttonStyle(.borderedProminent)
                    Spacer()
                    Button(language.t("Cerrar sesión")) { account(logout: true) }
                }
                Text(language.t("Se abrirá el navegador. Las consultas usan tu plan de ChatGPT."))
                    .font(.caption).foregroundStyle(.secondary)
            } else if let credential {
                LabeledContent(language.t("Clave API")) {
                    SecureField(credential.variable, text: credential.key)
                        .id(provider)
                }
                Text(language.t("Clave temporal. Si está vacía, se usa la variable de entorno."))
                    .font(.caption).foregroundStyle(.secondary)
            }
        }
        .panelCard()
        .disabled(engine.active)
    }

    var canSend: Bool {
        !engine.active && !dictation.busy && !command.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 13) {
            HStack(spacing: 9) {
                Image(nsImage: NSApp.applicationIconImage)
                    .resizable()
                    .scaledToFit()
                    .frame(width: 36, height: 36)
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 1) {
                    Text("Deepdive").font(.system(size: 19, weight: .semibold))
                    Text(provider.name + (connection.model.isEmpty ? "" : " · " + connection.model))
                        .font(.caption).foregroundStyle(.secondary).lineLimit(1)
                }
                Spacer()
                Circle()
                    .fill(engine.phase == .failed ? Color.red : engine.active ? Color.orange : Color.green)
                    .frame(width: 8, height: 8)
                Text(language.t(engine.phase.rawValue))
                    .font(.caption.weight(.medium))
                    .foregroundStyle(engine.phase == .failed ? Color.red : Color.secondary)
                    .multilineTextAlignment(.trailing)
                Button {
                    settings.toggle()
                } label: {
                    Label(language.t("Ajustes"), systemImage: "gearshape")
                }
                .labelStyle(.iconOnly)
                .buttonStyle(.borderless)
                .font(.title3)
                .help(language.t("Ajustes"))
            }
            if settings {
                Picker(language.t("Idioma"), selection: $language) {
                    ForEach(InterfaceLanguage.allCases) { item in Text(item.name).tag(item) }
                }
                .pickerStyle(.segmented)
                modelSettings
                Picker(language.t("Dictado local"), selection: $dictation.backend) {
                    Text("TinyASR").tag(Dictation.Backend.tiny)
                    Text("Whisper").tag(Dictation.Backend.whisper)
                }
                .disabled(dictation.busy)
                if dictation.backend == .whisper {
                    Button(language.t("Seleccionar modelo Whisper…")) { dictation.chooseModel(language: language) }
                        .disabled(dictation.busy)
                }
            }
            if provider == .ollama {
                Toggle(language.t("Incluir ventana con Ollama"), isOn: $includeLocalWindow)
                    .toggleStyle(.switch).controlSize(.small).disabled(engine.active)
            } else {
                Toggle(language.t("Enviar captura y título de ventana a") + " " + provider.name,
                       isOn: $shareWindow)
                    .toggleStyle(.switch).controlSize(.small)
                    .disabled(engine.active)
            }
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Image(systemName: "macwindow").font(.title2).foregroundStyle(.secondary)
                    VStack(alignment: .leading, spacing: 3) {
                        Text(language.t("Ventana objetivo")).font(.caption).foregroundStyle(.secondary)
                        Text(engine.targetName.isEmpty ? language.t("Sin aplicación seleccionada") : engine.targetName)
                            .font(.subheadline.weight(.semibold))
                        if !engine.windowTitle.isEmpty {
                            Text(engine.windowTitle).font(.caption).foregroundStyle(.secondary).lineLimit(2)
                        }
                    }
                }
                HStack {
                    Spacer()
                    if engine.targetName != "Firefox",
                       !NSRunningApplication.runningApplications(withBundleIdentifier: "org.mozilla.firefox").isEmpty {
                        Button(language.t("Usar Firefox"), action: selectFirefox).disabled(engine.active)
                    }
                    Button(language.t("Inspeccionar ventana")) {
                        submit(language.t("Describe brevemente lo que se ve en la ventana capturada. No ejecutes ninguna acción."), language, true, connection)
                    }
                    .disabled(!connection.capture || engine.active || dictation.busy || engine.targetName.isEmpty)
                }
            }
            .panelCard()
            HStack(spacing: 10) {
                TextField(language.t("Escribe una orden"), text: $command, axis: .vertical)
                    .lineLimit(1...4)
                    .textFieldStyle(.plain)
                    .font(.system(size: 15))
                    .focused($inputFocused)
                    .onSubmit(send)
                    .disabled(engine.active)
                Button(language.t("Enviar"), action: send)
                    .buttonStyle(.borderedProminent)
                    .disabled(!canSend)
                Button(action: dictation.toggle) {
                    Image(systemName: dictation.recording ? "stop.circle.fill" : "mic")
                        .foregroundStyle(dictation.recording ? Color.red : Color.primary)
                }
                .disabled(engine.active || (dictation.busy && !dictation.recording))
                .accessibilityLabel(language.t(dictation.recording ? "Detener dictado" : "Dictado local"))
                .help(language.t(dictation.recording ? "Finalizar la grabación" : "Dictado local"))
            }
            .panelCard()
            if !dictation.status.isEmpty {
                Text(language.t(dictation.status)).font(.caption).foregroundStyle(.secondary)
            }
            if dictation.needsModel && dictation.backend == .whisper {
                Button(language.t("Seleccionar modelo Whisper…")) { dictation.chooseModel(language: language) }.font(.caption)
            }
            if engine.active {
                HStack {
                    if engine.phase == .capturing || engine.phase == .running || engine.phase == .starting || engine.phase == .acting {
                        ProgressView().controlSize(.small)
                    }
                    Button(language.t(engine.approval == nil ? "Detener" : "Cancelar"), role: .destructive, action: engine.stop)
                    Spacer()
                    if engine.approval != nil {
                        Button(language.t("Confirmar acción"), action: approve)
                            .buttonStyle(.borderedProminent)
                            .disabled(!accessibility)
                    }
                }
            }
            if let action = engine.approval {
                ScrollView {
                    Text(action).textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .frame(maxHeight: 105)
                .panelCard()
            }
            if !engine.activity.isEmpty {
                VStack(alignment: .leading, spacing: 4) {
                    Text(language.t("Actividad")).font(.caption.weight(.semibold))
                    ForEach(Array(engine.activity.suffix(6).enumerated()), id: \.offset) { _, step in
                        Label(step, systemImage: "circle.fill")
                            .font(.caption2).foregroundStyle(.secondary)
                    }
                }
            }
            if !engine.response.isEmpty {
                ScrollView {
                    Text(engine.response)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .textSelection(.enabled)
                }
                .frame(maxHeight: 150)
                .panelCard()
            }
            if !engine.detail.isEmpty {
                Text(engine.detail)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(5)
                    .textSelection(.enabled)
            }
            if !screen || !accessibility {
                Text(permissionNote)
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            Divider()
            HStack(spacing: 10) {
                if !screen { Button(language.t("Grabación de pantalla"), action: requestScreen) }
                if !accessibility { Button(language.t("Accesibilidad"), action: requestAccessibility) }
                Spacer()
                if let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String {
                    Text("v\(version)").monospacedDigit().foregroundStyle(.secondary)
                }
                Button(language.t("Salir")) { NSApp.terminate(nil) }
            }
            .font(.caption)
        }
        .padding(18)
        .frame(width: MenuPanel.width)
        .onExitCommand(perform: close)
        .onChange(of: dictation.transcript) { _, text in
            guard !text.isEmpty else { return }
            command = command.isEmpty ? text : "\(command) \(text)"
            inputFocused = true
        }
        .onAppear {
            refreshPermissions()
            inputFocused = !engine.active
        }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in
            refreshPermissions()
        }
    }

    private func send() {
        guard canSend else { return }
        let text = command
        command = ""
        submit(text, language, false, connection)
    }

    private func refreshPermissions() {
        screen = CGPreflightScreenCaptureAccess()
        accessibility = AXIsProcessTrusted()
    }

    private var permissionNote: String {
        if !screen && !accessibility {
            return language.t("Puedes conversar por texto. Para ver la pantalla y actuar, activa Grabación de pantalla y Accesibilidad.")
        }
        return language.t(screen
            ? "Activa Accesibilidad para que Deepdive pueda hacer clic y escribir."
            : "Activa Grabación de pantalla para que Deepdive pueda ver la ventana.")
    }

    private func requestScreen() {
        if !CGRequestScreenCaptureAccess() {
            openSettings("Privacy_ScreenCapture")
        }
        refreshPermissions()
    }

    private func requestAccessibility() {
        openSettings("Privacy_Accessibility")
    }

    private func openSettings(_ pane: String) {
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?\(pane)") {
            NSWorkspace.shared.open(url)
        }
    }
}
