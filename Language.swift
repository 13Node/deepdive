// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

enum InterfaceLanguage: String, CaseIterable, Identifiable {
    case es, en, pt
    var id: String { rawValue }

    var name: String {
        switch self {
        case .es: return "Español"
        case .en: return "English"
        case .pt: return "Português"
        }
    }

    static let key = "DeepdiveInterfaceLanguage"
    static var selected: Self {
        Self(rawValue: UserDefaults.standard.string(forKey: key) ?? "") ?? .es
    }

    func t(_ text: String) -> String {
        guard self != .es, let pair = Self.translations[text] else { return text }
        return self == .en ? pair.0 : pair.1
    }

    private static let translations: [String: (String, String)] = [
        "Abrir Deepdive": ("Open Deepdive", "Abrir Deepdive"),
        "Salir de Deepdive": ("Quit Deepdive", "Sair do Deepdive"),
        "Ajustes": ("Settings", "Configurações"),
        "Idioma": ("Language", "Idioma"),
        "Disponible": ("Ready", "Disponível"),
        "Iniciando": ("Starting", "Iniciando"),
        "Capturando la ventana": ("Capturing the window", "Capturando a janela"),
        "Consultando modelo": ("Asking model", "Consultando o modelo"),
        "Continuar con ChatGPT": ("Continue with ChatGPT", "Continuar com ChatGPT"),
        "Cerrar sesión": ("Sign out", "Sair da conta"),
        "Automático según tu plan": ("Automatic for your plan", "Automático conforme o plano"),
        "Conectando con ChatGPT": ("Connecting to ChatGPT", "Conectando ao ChatGPT"),
        "Se abrirá el navegador. Las consultas usan tu plan de ChatGPT.": ("Your browser will open. Requests use your ChatGPT plan.", "O navegador será aberto. As consultas usam seu plano do ChatGPT."),
        "Proveedor": ("Provider", "Provedor"),
        "Modelo": ("Model", "Modelo"),
        "Clave API": ("API key", "Chave de API"),
        "Automático (.env o perfil)": ("Automatic (.env or profile)", "Automático (.env ou perfil)"),
        "Clave temporal. Si está vacía, se usa la variable de entorno.": ("Temporary key. Leave blank to use the environment variable.", "Chave temporária. Deixe em branco para usar a variável de ambiente."),
        "Enviar captura y título de ventana a": ("Send screenshot and window title to", "Enviar captura e título da janela para"),
        "Esperando confirmación": ("Awaiting confirmation", "Aguardando confirmação"),
        "Ejecutando la acción": ("Performing the action", "Executando a ação"),
        "Deteniendo": ("Stopping", "Parando"),
        "Terminado": ("Finished", "Concluído"),
        "Detenido": ("Stopped", "Interrompido"),
        "Error de Deepdive": ("Deepdive error", "Erro do Deepdive"),
        "Actividad": ("Activity", "Atividade"),
        "Ventana objetivo": ("Target window", "Janela de destino"),
        "Sin aplicación seleccionada": ("No app selected", "Nenhum aplicativo selecionado"),
        "Usar Firefox": ("Use Firefox", "Usar o Firefox"),
        "Inspeccionar ventana": ("Inspect window", "Inspecionar a janela"),
        "Describe brevemente lo que se ve en la ventana capturada. No ejecutes ninguna acción.": ("Briefly describe what is visible in the captured window. Do not perform any action.", "Descreva brevemente o que aparece na janela capturada. Não execute nenhuma ação."),
        "Escribe una orden": ("Enter a command", "Digite um comando"),
        "Enviar": ("Send", "Enviar"),
        "Cancelar": ("Cancel", "Cancelar"),
        "Detener": ("Stop", "Parar"),
        "Confirmar acción": ("Confirm action", "Confirmar ação"),
        "Grabación de pantalla": ("Screen Recording", "Gravação de tela"),
        "Accesibilidad": ("Accessibility", "Acessibilidade"),
        "Salir": ("Quit", "Sair"),
        "Ventana capturada.": ("Window captured.", "Janela capturada."),
        "Deepdive responderá solo por texto, sin hacer clic ni escribir.": ("Deepdive will answer in text only, without clicking or typing.", "O Deepdive responderá apenas por texto, sem clicar nem escrever."),
        "macOS no permite capturar la pantalla a esta instancia de Deepdive.": ("macOS has not granted screen capture to this instance of Deepdive.", "O macOS não concedeu captura de tela a esta instância do Deepdive."),
        "macOS no permitió listar las ventanas.": ("macOS could not list the windows.", "O macOS não permitiu listar as janelas."),
        "macOS no permitió capturar la ventana.": ("macOS could not capture the window.", "O macOS não permitiu capturar a janela."),
        "No encontré una ventana visible de la aplicación seleccionada.": ("I couldn't find a visible window for the selected app.", "Não encontrei uma janela visível do aplicativo selecionado."),
        "No hay una aplicación objetivo. Abre una ventana y vuelve al panel.": ("No target app. Open a window and return to the panel.", "Não há um aplicativo de destino. Abra uma janela e volte ao painel."),
        "No se pudo preparar la imagen de la ventana.": ("The window image could not be prepared.", "Não foi possível preparar a imagem da janela."),
        "Activa Accesibilidad para ejecutar la acción.": ("Enable Accessibility to perform the action.", "Ative a Acessibilidade para executar a ação."),
        "La aplicación o ventana activa cambió. Vuelve a pedir la acción.": ("The active app or window changed. Request the action again.", "O aplicativo ou a janela ativa mudou. Peça a ação novamente."),
        "La ventana cambió desde la captura. Vuelve a pedir la acción.": ("The window changed after the capture. Request the action again.", "A janela mudou após a captura. Peça a ação novamente."),
        "Acción inválida": ("Invalid action", "Ação inválida"),
        "Acción ejecutada.": ("Action performed.", "Ação executada."),
        "Clic al %d %% del ancho y %d %% del alto de esta ventana.": ("Click at %d%% of this window’s width and %d%% of its height.", "Clicar a %d%% da largura e %d%% da altura desta janela."),
        "Desplazar hacia abajo en esta ventana.": ("Scroll down in this window.", "Rolar para baixo nesta janela."),
        "Desplazar hacia arriba en esta ventana.": ("Scroll up in this window.", "Rolar para cima nesta janela."),
        "Escribir en el campo activo:": ("Type in the focused field:", "Digitar no campo ativo:"),
        "Puedes conversar por texto. Para ver la pantalla y actuar, activa Grabación de pantalla y Accesibilidad.": ("Text chat is available. Enable Screen Recording and Accessibility for desktop control.", "A conversa por texto está disponível. Ative Gravação de tela e Acessibilidade para controlar a área de trabalho."),
        "Activa Accesibilidad para que Deepdive pueda hacer clic y escribir.": ("Enable Accessibility so Deepdive can click and type.", "Ative a Acessibilidade para que o Deepdive possa clicar e digitar."),
        "Activa Grabación de pantalla para que Deepdive pueda ver la ventana.": ("Enable Screen Recording so Deepdive can see the window.", "Ative a Gravação de tela para que o Deepdive possa ver a janela."),
        "Detener dictado": ("Stop dictation", "Parar ditado"),
        "Dictado local": ("Local dictation", "Ditado local"),
        "Incluir ventana con Ollama": ("Include window with Ollama", "Incluir janela com Ollama"),
        "No se pudo transcribir el audio.": ("Could not transcribe audio.", "Não foi possível transcrever o áudio."),
        "El dictado no respondió en 90 segundos.": ("Dictation timed out after 90 seconds.", "O ditado não respondeu em 90 segundos."),
        "Finalizar la grabación": ("Finish recording", "Finalizar a gravação"),
        "Seleccionar modelo Whisper…": ("Select a Whisper model…", "Selecionar modelo Whisper…"),
        "Seleccionar el modelo de Whisper": ("Select a Whisper model", "Selecionar o modelo do Whisper"),
        "Selecciona un archivo GGML de Whisper, por ejemplo ggml-large-v3-turbo.bin.": ("Choose a Whisper GGML file, such as ggml-large-v3-turbo.bin.", "Selecione um arquivo GGML do Whisper, como ggml-large-v3-turbo.bin."),
        "Modelo seleccionado. Pulsa el micrófono para dictar.": ("Model selected. Click the microphone to dictate.", "Modelo selecionado. Clique no microfone para ditar."),
        "Whisper local requiere whisper-cli de whisper.cpp.": ("Local Whisper requires whisper-cli from whisper.cpp.", "O Whisper local requer whisper-cli do whisper.cpp."),
        "Selecciona el archivo del modelo Whisper local.": ("Select the local Whisper model file.", "Selecione o arquivo do modelo Whisper local."),
        "Micrófono autorizado. Pulsa el micrófono para dictar.": ("Microphone allowed. Click the microphone to dictate.", "Microfone autorizado. Clique no microfone para ditar."),
        "Activa Deepdive en Privacidad y seguridad → Micrófono.": ("Enable Deepdive under Privacy & Security → Microphone.", "Ative o Deepdive em Privacidade e Segurança → Microfone."),
        "No se pudo iniciar el micrófono.": ("Could not start the microphone.", "Não foi possível iniciar o microfone."),
        "Grabando. Pulsa el micrófono para terminar.": ("Recording. Click the microphone to finish.", "Gravando. Clique no microfone para terminar."),
        "La grabación fue demasiado corta.": ("The recording was too short.", "A gravação foi curta demais."),
        "Whisper o su modelo ya no están disponibles.": ("Whisper or its model is unavailable.", "O Whisper ou seu modelo não está disponível."),
        "Transcribiendo en el Mac…": ("Transcribing on this Mac…", "Transcrevendo neste Mac…"),
        "Dictado listo. Revisa el texto y pulsa Enviar.": ("Dictation ready. Review the text and click Send.", "Ditado pronto. Revise o texto e clique em Enviar."),
        "No se detectó una frase.": ("No speech was detected.", "Nenhuma fala foi detectada."),
        "Whisper no respondió en 90 segundos.": ("Whisper did not respond within 90 seconds.", "O Whisper não respondeu em 90 segundos."),
        "El motor no arrancó en 15 segundos.": ("The engine did not start within 15 seconds.", "O motor não iniciou em 15 segundos."),
        "La captura de ventana no respondió en 15 segundos.": ("Window capture did not respond within 15 seconds.", "A captura da janela não respondeu em 15 segundos."),
        "No llegó respuesta del motor en 95 segundos.": ("The engine did not respond within 95 seconds.", "O motor não respondeu em 95 segundos."),
        "El motor respondió, pero no cerró la sesión.": ("The engine replied but did not close the session.", "O motor respondeu, mas não encerrou a sessão."),
        "La acción se detuvo al superar el tiempo de ejecución.": ("The action timed out and was stopped.", "A ação foi interrompida ao exceder o tempo limite."),
        "Error del motor.": ("Engine error.", "Erro do motor."),
        "El motor se cerró con el código %d.": ("The engine exited with code %d.", "O motor encerrou com o código %d."),
        "Whisper no pudo transcribir (código %d).": ("Whisper could not transcribe (code %d).", "O Whisper não conseguiu transcrever (código %d)."),
    ]
}
