// SPDX-License-Identifier: AGPL-3.0-only
import Combine
import Foundation

enum ModelProvider: String, CaseIterable {
    case ollama, chatgpt, openai, anthropic, deepseek
    var name: String {
        switch self {
        case .ollama: return "Ollama"
        case .chatgpt: return "ChatGPT"
        case .deepseek: return "DeepSeek"
        case .openai: return "OpenAI API"
        case .anthropic: return "Claude"
        }
    }
}

struct ModelConnection {
    let provider: ModelProvider
    let model: String
    let key: String
    let capture: Bool
}

@MainActor
final class Engine: ObservableObject {
    enum Phase: String {
        case idle = "Disponible"
        case capturing = "Capturando la ventana"
        case starting = "Iniciando"
        case running = "Consultando modelo"
        case signingIn = "Conectando con ChatGPT"
        case reviewing = "Esperando confirmación"
        case acting = "Ejecutando la acción"
        case stopping = "Deteniendo"
        case done = "Terminado"
        case stopped = "Detenido"
        case failed = "Error de Deepdive"
    }

    @Published private(set) var phase: Phase = .idle
    @Published private(set) var response = ""
    @Published private(set) var detail = ""
    @Published private(set) var active = false
    @Published private(set) var approval: String?
    @Published private(set) var activity: [String] = []
    @Published private(set) var targetName = ""
    @Published private(set) var windowTitle = ""

    private struct Event: Decodable {
        let type: String
        let text: String?
        let action: MacDesktop.Action?
    }

    @MainActor private final class Session {
        let child = Process()
        let input = Pipe()
        let output = Pipe()
        let prompt: String
        let language: InterfaceLanguage
        let owner: pid_t?
        let connection: ModelConnection
        let inspection: Bool
        var accountLogout: Bool?
        var snapshot: MacDesktop.Snapshot?
        var image: String?
        var action: MacDesktop.Action?
        var task: Task<Void, Never>?
        var stateClosed = false
        var exitCode: Int32?
        var finished = false
        var failed = false
        var cancelled = false
        var launched = false
        var watchdog: Task<Void, Never>?

        init(prompt: String, owner: pid_t?, language: InterfaceLanguage, inspection: Bool, connection: ModelConnection) {
            self.connection = connection
            self.prompt = prompt
            self.owner = owner
            self.language = language
            self.inspection = inspection
        }
    }

    private var session: Session?
    private let executable: URL
    private let profile: URL
    private let environment: URL?

    init(executable: URL, profile: URL, environment: URL? = nil) {
        self.executable = executable
        self.profile = profile
        self.environment = environment
    }

    func setTarget(_ name: String) {
        guard !active, targetName != name else { return }
        targetName = name
        windowTitle = ""
    }

    func run(_ text: String, owner: pid_t?, language: InterfaceLanguage, inspection: Bool, connection: ModelConnection, accountLogout: Bool? = nil) {
        let prompt = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard session == nil, !prompt.isEmpty else { return }
        detail = ""
        response = ""
        approval = nil
        activity = []
        windowTitle = ""
        let current = Session(prompt: prompt, owner: owner, language: language, inspection: inspection, connection: connection)
        current.accountLogout = accountLogout
        active = true
        session = current
        guard accountLogout == nil && connection.capture else {
            start(current)
            return
        }
        mark(.capturing, language: language)
        setTimeout(current, seconds: 15, message: "La captura de ventana no respondió en 15 segundos.")
        current.task = Task { [weak self, weak current] in
            guard let self, let current else { return }
            do {
                guard let owner = current.owner else {
                    throw MacDesktop.Failure(language.t("No hay una aplicación objetivo. Abre una ventana y vuelve al panel."))
                }
                let snapshot = try await MacDesktop.capture(owner: owner, language: language)
                guard let image = snapshot.encoded else {
                    throw MacDesktop.Failure(language.t("No se pudo preparar la imagen de la ventana."))
                }
                guard self.session === current, !Task.isCancelled else { return }
                current.snapshot = snapshot
                current.image = image
                self.windowTitle = snapshot.title
                self.activity.append(language.t("Ventana capturada."))
            } catch {
                guard self.session === current, !Task.isCancelled else { return }
                if current.inspection {
                    current.watchdog?.cancel()
                    self.detail = error.localizedDescription
                    self.session = nil
                    self.active = false
                    self.mark(.failed, language: language)
                    return
                }
                self.detail = error.localizedDescription + " " + language.t("Deepdive responderá solo por texto, sin hacer clic ni escribir.")
                self.activity.append(language.t("Deepdive responderá solo por texto, sin hacer clic ni escribir."))
            }
            guard self.session === current, !Task.isCancelled else { return }
            self.start(current)
        }
    }

    private func start(_ current: Session) {
        let child = current.child
        child.executableURL = executable
        child.arguments = ["--config", profile.path] + (environment.map { ["--env", $0.path] } ?? [])
        child.standardInput = current.input
        child.standardOutput = current.output
        child.standardError = FileHandle.nullDevice
        child.terminationHandler = { [weak self, weak current] process in
            let code = process.terminationStatus
            DispatchQueue.main.async {
                guard let self, let current, self.session === current else { return }
                current.exitCode = code
                self.finalize(current)
            }
        }
        mark(.starting, language: current.language)
        do {
            try child.run()
            current.launched = true
            receive(current)
            setTimeout(current, seconds: 15, message: "El motor no arrancó en 15 segundos.")
        } catch {
            detail = error.localizedDescription
            mark(.failed, language: current.language)
            active = false
            session = nil
        }
    }

    private func receive(_ current: Session) {
        let handle = current.output.fileHandleForReading
        DispatchQueue.global(qos: .userInitiated).async { [weak self, weak current] in
            var buffer = Data()
            while true {
                let bytes = handle.availableData
                if bytes.isEmpty { break }
                buffer.append(bytes)
                while let newline = buffer.firstIndex(of: 10) {
                    let event = try? JSONDecoder().decode(Event.self, from: buffer.prefix(upTo: newline))
                    buffer.removeSubrange(...newline)
                    DispatchQueue.main.async {
                        guard let self, let current, self.session === current else { return }
                        if let event { self.consume(event, from: current) }
                    }
                }
            }
            DispatchQueue.main.async {
                guard let self, let current, self.session === current else { return }
                current.stateClosed = true
                self.finalize(current)
            }
        }
    }

    private func consume(_ event: Event, from current: Session) {
        guard !current.cancelled else { return }
        switch event.type {
        case "ready":
            if let logout = current.accountLogout {
                send(["type": "account", "logout": logout], to: current)
                return
            }
            var payload: [String: Any] = ["type": "prompt", "text": current.prompt, "capture": false,
                                          "language": current.language.rawValue, "read_only": current.inspection]
            let connection = current.connection
            payload["connection"] = ["provider": connection.provider.rawValue,
                                     "model": connection.model, "api_key": connection.key]
            if let image = current.image {
                payload["image"] = image
                payload["window"] = [targetName, windowTitle].filter { !$0.isEmpty }.joined(separator: " · ")
            }
            send(payload, to: current)
        case "running":
            mark(current.accountLogout == nil ? .running : .signingIn, language: current.language)
            let seconds = current.accountLogout != nil ? 215 : current.connection.provider == .chatgpt ? 115 : 95
            setTimeout(current, seconds: seconds, message: "No llegó respuesta del motor en \(seconds) segundos.")
        case "delta":
            response.append(event.text ?? "")
        case "text":
            response = event.text ?? ""
        case "notice":
            detail = event.text ?? ""
        case "approval":
            current.watchdog?.cancel()
            guard let action = event.action, current.snapshot != nil else {
                current.failed = true
                detail = current.language.t("Acción inválida")
                stop()
                return
            }
            current.action = action
            approval = action.description(current.language)
            mark(.reviewing, language: current.language)
        case "finished":
            current.finished = true
            setTimeout(current, seconds: 5, message: "El motor respondió, pero no cerró la sesión.")
        case "error":
            current.failed = true
            detail = event.text ?? current.language.t("Error del motor.")
        default:
            break
        }
    }

    func approve(restorePanel: @escaping @MainActor () -> Void) {
        guard let current = session, approval != nil, let snapshot = current.snapshot,
              let action = current.action else { restorePanel(); return }
        approval = nil
        mark(.acting, language: current.language)
        current.task = Task { [weak self, weak current] in
            guard let self, let current else { return }
            do {
                try await MacDesktop.perform(action, snapshot: snapshot, language: current.language)
                guard self.session === current, !Task.isCancelled else { return }
                self.detail = current.language.t("Acción ejecutada.")
                self.activity.append(self.detail)
                self.send(["type": "approve"], to: current)
                self.setTimeout(current, seconds: 15, message: "La acción se detuvo al superar el tiempo de ejecución.")
            } catch {
                guard self.session === current, !Task.isCancelled else { return }
                current.failed = true
                self.detail = error.localizedDescription
                self.stop()
            }
            restorePanel()
        }
    }

    func stop() {
        guard let current = session, !current.cancelled else { return }
        current.cancelled = true
        approval = nil
        mark(.stopping, language: current.language)
        current.task?.cancel()
        current.watchdog?.cancel()
        try? current.input.fileHandleForWriting.close()
        if !current.launched {
            session = nil
            active = false
            mark(current.failed ? .failed : .stopped, language: current.language)
        } else if current.child.isRunning {
            current.child.terminate()
        }
    }

    private func setTimeout(_ current: Session, seconds: Int, message: String) {
        current.watchdog?.cancel()
        current.watchdog = Task { [weak self, weak current] in
            do { try await Task.sleep(for: .seconds(seconds)) }
            catch { return }
            guard let self, let current, self.session === current,
                  !current.launched || current.child.isRunning else { return }
            current.failed = true
            self.detail = current.language.t(message)
            self.stop()
        }
    }

    private func send(_ payload: [String: Any], to current: Session) {
        do {
            var bytes = try JSONSerialization.data(withJSONObject: payload)
            bytes.append(10)
            try current.input.fileHandleForWriting.write(contentsOf: bytes)
        } catch {
            current.failed = true
            detail = error.localizedDescription
            stop()
        }
    }

    private func finalize(_ current: Session) {
        guard let code = current.exitCode, current.stateClosed else { return }
        current.watchdog?.cancel()
        try? current.input.fileHandleForWriting.close()
        session = nil
        active = false
        approval = nil
        if current.cancelled && !current.failed {
            mark(.stopped, language: current.language)
        } else if code == 0 && current.finished && !current.failed {
            mark(.done, language: current.language)
        } else {
            mark(.failed, language: current.language)
            if detail.isEmpty {
                detail = String(format: current.language.t("El motor se cerró con el código %d."), code)
            }
        }
    }

    private func mark(_ phase: Phase, language: InterfaceLanguage) {
        self.phase = phase
        activity.append(language.t(phase.rawValue))
    }
}
