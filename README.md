<div align="center">
  <img src="Assets/AppIcon.png" alt="Icono de Deepdive" width="112" height="112">
  <h1>Deepdive</h1>
  <p>Un asistente de escritorio que puede ver tu pantalla y pedirte permiso para actuar.</p>
  <p><strong>Un proyecto de <a href="https://13node.com/">13Node.com</a></strong> · Madrid y Tenerife</p>
  <p><a href="https://deepdive.13node.com/">Web y demo</a> · <a href="#primeros-pasos">Instalación</a> · <a href="#elige-un-modelo">Modelos</a> · <a href="#privacidad-y-permisos">Privacidad</a> · <a href="LICENSE">Licencia AGPLv3</a></p>
</div>

Deepdive vive en la barra de menús de macOS o en la bandeja de Windows y Linux. Puedes preguntarle «¿Qué significa este aviso?», pedirle que describa una ventana o proponerle una tarea como «Desplázate hacia abajo». Si el modelo propone un clic, un desplazamiento o escribir en el campo activo, verás la acción antes de decidir si la ejecutas.

**Empieza en local con Ollama** o conecta ChatGPT, OpenAI API, Claude o DeepSeek. Cada orden admite una sola acción y requiere tu confirmación para ejecutarla.

> **¿Necesitas software a medida para tu empresa?** En [13Node.com](https://13node.com/) desarrollamos aplicaciones con Laravel, webs y tiendas WooCommerce. [Cuéntanos qué quieres construir →](https://13node.com/)

## Primeros pasos

Abre [Descargas de Deepdive](https://github.com/13Node/deepdive/releases) y busca el paquete de tu plataforma en **Assets**. Los paquetes incluyen el motor. No necesitas instalar Rust ni herramientas de desarrollo para usarlos. Si no aparece tu archivo, aún no hay una descarga publicada para ese sistema. Los enlaces **Source code** son para desarrolladores.

| Sistema | Archivo | Cómo abrirlo |
| --- | --- | --- |
| macOS 14+ · Apple Silicon | `Deepdive-macos-arm64.zip` | Descomprime, arrastra `Deepdive.app` a Aplicaciones y ábrela. |
| Windows x64 | `Deepdive-windows-x64.zip` | Extrae la carpeta completa y abre `Deepdive.exe`. |
| Linux x64 · glibc 2.35+ | `Deepdive-linux-x64.tar.gz` | Extrae la carpeta y ejecuta `Deepdive` desde ella. |

Cada paquete lleva un archivo de verificación `.sha256` por separado. Las compilaciones de desarrollo para Mac tienen firma ad hoc y pueden quedar bloqueadas por Gatekeeper. Windows también puede mostrar una advertencia para ejecutables sin firma.

Puedes usar un proveedor en la nube sin instalar Ollama. Para trabajar en local, sigue las instrucciones de [Ollama](#elige-un-modelo).

### macOS

Pulsa las dos flechas de la barra de menús. Abre **Ajustes** para seleccionar el proveedor y el idioma del panel (español, inglés o portugués). Para probar la visión, activa otra aplicación, vuelve a Deepdive y pulsa **Inspeccionar ventana**. Concede **Grabación de pantalla** para capturar la ventana y **Accesibilidad** para ejecutar acciones.

**Dictado local opcional.** Instala `whisper-cli` de [whisper.cpp](https://github.com/ggml-org/whisper.cpp) con `brew install whisper-cpp`, concede acceso al micrófono y selecciona un modelo GGML multilingüe en el panel o en `DEEPDIVE_WHISPER_MODEL`. Pulsa el micrófono para empezar y vuelve a pulsarlo para terminar. Revisa el texto antes de enviarlo. La grabación se procesa en una carpeta temporal.

### Windows y Linux

Mantén el lanzador y el motor en la misma carpeta. Elige **Dar una orden…** en la bandeja del sistema. El panel utiliza OpenGL. El panel portátil está en español y empieza en modo texto.

| Entorno | Captura y control |
| --- | --- |
| Windows | PowerShell captura la pantalla principal. El control de aplicaciones elevadas depende de los permisos del proceso. |
| Linux con X11 | Instala ImageMagick para capturar. Usa una sola pantalla para los clics. |
| Linux con Wayland | En compositores compatibles, instala `grim` para capturar. El control de entrada está deshabilitado. |

La bandeja de Linux requiere StatusNotifierItem. En GNOME puede hacer falta una extensión. El aviso de fallo al abrir el panel usa `zenity`. La prueba interactiva de Windows y Linux está pendiente.

## Elige un modelo

Cada sesión del panel empieza con Ollama. Cambia de proveedor en **Ajustes** en macOS o en el selector del panel portátil. En Mac se recuerda el identificador de cada modelo.

| Proveedor | Cómo conectarlo |
| --- | --- |
| Ollama | Instala [Ollama](https://ollama.com/download) y ejecuta `ollama pull gemma4:e4b`. Para cambiar de modelo, escribe el nombre local en el panel. |
| ChatGPT | Pulsa **Continuar con ChatGPT** y autoriza el [uso del plan](https://developers.openai.com/siwc/token-sharing-open-source/sign-in) en el navegador. Vuelve al panel para comprobar el resultado. Deja el modelo vacío para usar el primero disponible en tu plan. |
| OpenAI API | Introduce una clave de [OpenAI](https://developers.openai.com/api/docs/quickstart) o configura `OPENAI_API_KEY`. |
| Claude | Introduce una clave de [Anthropic](https://platform.claude.com/) o configura `ANTHROPIC_API_KEY`. |
| DeepSeek | Introduce una clave o configura `DEEPSEEK_API_KEY`. El modelo predeterminado es [deepseek-flash](https://api-docs.deepseek.com/guides/vision/). |

Selecciona un modelo de tu cuenta compatible con imágenes si necesitas visión. Las API pueden generar costes. Si ChatGPT no autoriza el uso del plan, Deepdive muestra un error y mantiene el proveedor seleccionado.

### Configuración opcional

Copia [.env.example](.env.example) a `.env` y completa solo las variables que necesites. Para Ollama, el modelo del panel tiene prioridad sobre `DEEPDIVE_MODEL` y el [perfil de ejemplo](config.example.toml). El motor acepta Ollama en una dirección HTTP de loopback, como `http://127.0.0.1:11434`.

| Sistema | Dónde colocar `.env` |
| --- | --- |
| macOS | En la raíz del proyecto al abrir la app de `build/`. Si la mueves, usa `~/.config/deepdive/.env`. |
| Windows | En `%APPDATA%/Deepdive/.env` o junto a los ejecutables. |
| Linux | En `$XDG_CONFIG_HOME/deepdive/.env` o `~/.config/deepdive/.env` por defecto, o junto a los ejecutables. |

## Privacidad y permisos

- **Texto.** Al enviar, la orden llega al proveedor seleccionado. Revisa el contenido antes de compartir información sensible.
- **Capturas.** Al cambiar a la nube se desactiva el envío de imágenes. Si lo activas, cada orden incluye la ventana y su título en el panel nativo de Mac o una captura del escritorio en el portátil. Con Ollama, el panel nativo intenta capturar la ventana en cada orden. El panel portátil permite elegir **Incluir captura**.
- **Acciones.** **Inspeccionar** solo describe la imagen. Antes de confirmar cualquier acción, revisa la propuesta y el campo activo. Puedes cancelar o detener la consulta.
- **Claves.** El campo de clave es temporal. El archivo `.env` guarda secretos en texto plano y está excluido de Git.
- **Sesión de ChatGPT.** Se admite una cuenta por perfil local. El motor guarda los tokens sin cifrar en `Deepdive/auth/chatgpt.json`, dentro de la carpeta de datos locales del usuario. En macOS y Linux el archivo tiene permisos `0600`. En Windows hereda los permisos del directorio. **Cerrar sesión** intenta revocar el acceso y elimina los tokens locales. Conserva el registro de la cuenta para futuros accesos. Si falla la revocación, desconecta la app desde los ajustes de ChatGPT.

## Desarrollo

Solo para compilar desde el código fuente, instala [Rust estable](https://rustup.rs/) y ejecuta los comandos desde la raíz del proyecto.

- **macOS 14 o posterior** requiere las herramientas de línea de comandos de Xcode. Ejecuta `./build.sh` y abre `build/Deepdive.app`.
- **Windows** requiere MSVC. **Debian y Ubuntu** necesitan `build-essential`, `pkg-config` y `libxkbcommon-dev`. Compila con `cargo build --release --locked --manifest-path engine/Cargo.toml --features tray --bins`. Abre `deepdive-tray` o `deepdive-tray.exe` en `engine/target/release/`.

El flujo [Paquetes de escritorio](.github/workflows/packages.yml) genera archivos descargables y sus sumas SHA-256 al ejecutarlo manualmente o con una etiqueta de versión `v*`. Los resultados se guardan como artefactos de Actions. La publicación en Releases es manual. Adjunta los paquetes y sus sumas a la versión que corresponda al código fuente usado. Comprueba los permisos, las licencias de dependencias y las firmas antes de distribuirlos.

El motor en [Rust](engine/src/main.rs) y las interfaces se comunican mediante JSON por líneas. El panel nativo usa [SwiftUI](App.swift) y el [portátil](engine/src/bin/panel/mod.rs) usa egui.

```sh
cargo fmt --manifest-path engine/Cargo.toml --check
cargo test --locked --manifest-path engine/Cargo.toml --features tray --bins
```

Para probar el panel portátil en Mac, compila con `cargo build --locked --manifest-path engine/Cargo.toml --features tray --bins` y abre `engine/target/debug/deepdive-tray`. El [flujo de CI](.github/workflows/engine.yml) prueba los binarios Rust en los tres sistemas y compila la aplicación nativa en macOS.

La compilación local de Mac usa firma ad hoc y reemplaza `build/Deepdive.app`. Cierra la instancia anterior y vuelve a abrirla. macOS puede pedir permisos de nuevo. Para notarizar, configura `DEEPDIVE_SIGN_IDENTITY` con un certificado **Developer ID Application** y `DEEPDIVE_NOTARY_PROFILE` con un perfil de `notarytool` del llavero.

Consulta la [guía de contribución](CONTRIBUTING.md) y la [política de seguridad](SECURITY.md).

## Licencia y créditos

Deepdive se publica bajo la [GNU Affero General Public License, versión 3](LICENSE) (`AGPL-3.0-only`). Si distribuyes una versión modificada, debes conservar la licencia y facilitar su código fuente correspondiente. Si modificas Deepdive y permites que otras personas interactúen con tu versión por red, debes ofrecerles de forma visible acceso gratuito al código correspondiente de esa versión. Puedes hacer cambios privados sin publicarlos.

Las dependencias conservan sus propias licencias. [DeskDive](https://github.com/lymvista/DeskDive) inspiró el proyecto. Consulta los [créditos](NOTICE).

**Desarrollado por [13Node.com](https://13node.com/)** · Diseño web y desarrollo de software a medida desde Madrid y Tenerife.
