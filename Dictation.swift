// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import AVFoundation
import Combine

@MainActor
final class Dictation: ObservableObject {
    enum Backend: String { case tiny, whisper }
    @Published var backend = Backend(rawValue: UserDefaults.standard.string(forKey: "DictationBackend") ?? "") ?? .tiny {
        didSet {
            UserDefaults.standard.set(backend.rawValue, forKey: "DictationBackend")
            needsModel = false
            status = ""
        }
    }
    @Published private(set) var status = ""
    @Published private(set) var transcript = ""
    @Published private(set) var recording = false
    @Published private(set) var busy = false
    @Published private(set) var needsModel = false

    private var recorder: AVAudioRecorder?
    private var directory: URL?
    private var timer: Task<Void, Never>?
    private var process: Process?
    private let files = FileManager.default
    private let modelKey = "WhisperModelPath"
    private let environment: URL?

    init(environment: URL? = nil) {
        self.environment = environment
    }

    private var model: String? {
        let saved = UserDefaults.standard.string(forKey: modelKey)
        let bundled = Bundle.main.url(forResource: "whisper-model-path", withExtension: "txt")
            .flatMap { try? String(contentsOf: $0, encoding: .utf8) }
            .map { $0.trimmingCharacters(in: .newlines) }
        return [saved, ProcessInfo.processInfo.environment["DEEPDIVE_WHISPER_MODEL"], configuredModel, bundled]
            .compactMap { $0 }.first { files.isReadableFile(atPath: $0) }
    }

    private var configuredModel: String? {
        guard let environment, let text = try? String(contentsOf: environment, encoding: .utf8) else { return nil }
        for line in text.split(whereSeparator: \.isNewline) {
            let fields = line.split(separator: "=", maxSplits: 1)
            if fields.count == 2 && fields[0].trimmingCharacters(in: .whitespaces) == "DEEPDIVE_WHISPER_MODEL" {
                return fields[1].trimmingCharacters(in: .whitespaces)
                    .trimmingCharacters(in: CharacterSet(charactersIn: "\"'"))
            }
        }
        return nil
    }

    private var executable: String? {
        ["/opt/homebrew/bin/whisper-cli", "/usr/local/bin/whisper-cli",
         files.homeDirectoryForCurrentUser.appendingPathComponent(".local/bin/whisper-cli").path]
            .first { files.isExecutableFile(atPath: $0) }
    }

    func chooseModel(language: InterfaceLanguage) {
        let panel = NSOpenPanel()
        panel.title = language.t("Seleccionar el modelo de Whisper")
        panel.message = language.t("Selecciona un archivo GGML de Whisper, por ejemplo ggml-large-v3-turbo.bin.")
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = false
        panel.begin { [weak self] result in
            guard let self, result == .OK, let url = panel.url else { return }
            UserDefaults.standard.set(url.path, forKey: self.modelKey)
            self.needsModel = false
            self.status = "Modelo seleccionado. Pulsa el micrófono para dictar."
        }
    }

    func toggle() {
        if recording {
            finishRecording()
            return
        }
        guard !busy else { return }
        guard backend == .tiny || executable != nil else {
            status = "Whisper local requiere whisper-cli de whisper.cpp."
            return
        }
        guard backend == .tiny || model != nil else {
            needsModel = true
            status = "Selecciona el archivo del modelo Whisper local."
            return
        }
        needsModel = false
        switch AVCaptureDevice.authorizationStatus(for: .audio) {
        case .authorized:
            startRecording()
        case .notDetermined:
            busy = true
            AVCaptureDevice.requestAccess(for: .audio) { granted in
                DispatchQueue.main.async {
                    self.busy = false
                    self.status = granted ? "Micrófono autorizado. Pulsa el micrófono para dictar."
                        : "Activa Deepdive en Privacidad y seguridad → Micrófono."
                }
            }
        default:
            status = "Activa Deepdive en Privacidad y seguridad → Micrófono."
        }
    }

    private func startRecording() {
        let folder = files.temporaryDirectory.appendingPathComponent("Deepdive-\(UUID().uuidString)", isDirectory: true)
        do {
            try files.createDirectory(at: folder, withIntermediateDirectories: false)
            directory = folder
            let mic = try AVAudioRecorder(url: folder.appendingPathComponent("dictado.wav"), settings: [
                AVFormatIDKey: kAudioFormatLinearPCM,
                AVSampleRateKey: 16_000,
                AVNumberOfChannelsKey: 1,
                AVLinearPCMBitDepthKey: 16,
                AVLinearPCMIsFloatKey: false,
                AVLinearPCMIsBigEndianKey: false,
            ])
            guard mic.record() else {
                status = "No se pudo iniciar el micrófono."
                cleanup()
                return
            }
            recorder = mic
            transcript = ""
            busy = true
            recording = true
            status = "Grabando. Pulsa el micrófono para terminar."
            timer = Task { [weak self] in
                do { try await Task.sleep(for: .seconds(60)) }
                catch { return }
                self?.finishRecording()
            }
        } catch {
            status = error.localizedDescription
            cleanup()
        }
    }

    func finishRecording() {
        guard let mic = recorder, let directory else { return }
        timer?.cancel()
        let duration = mic.currentTime
        mic.stop()
        recorder = nil
        recording = false
        guard duration >= 0.3 else {
            status = "La grabación fue demasiado corta."
            cleanup()
            return
        }
        let output = directory.appendingPathComponent("texto")
        let child = Process()
        if backend == .tiny {
            child.executableURL = Bundle.main.bundleURL.appendingPathComponent("Contents/Helpers/deepdive-engine")
            child.arguments = ["--dictate", InterfaceLanguage.selected.rawValue, mic.url.path, output.appendingPathExtension("txt").path]
        } else if let executable, let model {
            child.executableURL = URL(fileURLWithPath: executable)
            child.arguments = ["-m", model, "-f", mic.url.path, "-l", "auto", "-nt", "-otxt", "-of", output.path]
        } else {
            status = "Whisper o su modelo ya no están disponibles."
            cleanup()
            return
        }
        status = "Transcribiendo en el Mac…"
        child.standardOutput = FileHandle.nullDevice
        child.standardError = FileHandle.nullDevice
        child.terminationHandler = { [weak self] finished in
            let code = finished.terminationStatus
            DispatchQueue.main.async {
                guard let self, self.process === finished else { return }
                let text = (try? String(contentsOf: output.appendingPathExtension("txt"), encoding: .utf8))?
                    .trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
                if code == 0 && !text.isEmpty {
                    self.transcript = text
                    self.status = "Dictado listo. Revisa el texto y pulsa Enviar."
                } else {
                    self.status = code == 0 ? "No se detectó una frase." : "No se pudo transcribir el audio."
                }
                self.cleanup()
            }
        }
        do {
            process = child
            try child.run()
            timer = Task { [weak self, weak child] in
                do { try await Task.sleep(for: .seconds(90)) }
                catch { return }
                guard let self, let child, self.process === child else { return }
                self.cancel()
                self.status = "El dictado no respondió en 90 segundos."
            }
        } catch {
            status = error.localizedDescription
            cleanup()
        }
    }

    func cancel() {
        recorder?.stop()
        recorder = nil
        if let process, process.isRunning { process.terminate() }
        cleanup()
    }

    private func cleanup() {
        timer?.cancel()
        timer = nil
        process = nil
        if let directory { try? files.removeItem(at: directory) }
        directory = nil
        recording = false
        busy = false
    }
}
