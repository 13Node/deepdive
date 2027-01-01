<div align="center">
  <img src="Assets/AppIcon.png" alt="Deepdive icon" width="112" height="112">
  <h1>Deepdive</h1>
  <p>A desktop assistant that can see your screen and asks before acting.</p>
  <p><strong>Built by <a href="https://13node.com/">13Node.com</a></strong> · Madrid and Tenerife</p>
  <p><a href="https://deepdive.13node.com/">Website and demo</a> · <a href="#getting-started">Install</a> · <a href="#choose-a-model">Models</a> · <a href="#local-dictation">Dictation</a> · <a href="#privacy-and-permissions">Privacy</a> · <a href="LICENSE">AGPLv3</a></p>
</div>

Ask “What does this warning mean?” from the macOS menu bar or the Windows and Linux system tray. Deepdive can explain a screenshot or suggest a click, a scroll or text to type in the active field. You can review and approve **one action per request**.

Run locally with **Ollama**, sign in with **ChatGPT**, or use an API key for **OpenAI, Claude or DeepSeek**. Text chat and read-only inspections show the answer as it arrives when the provider supports streaming. Deepdive waits for the full response before showing an action for approval.

> **Need custom software for your business?** [13Node.com](https://13node.com/) builds Laravel applications, websites and WooCommerce stores. [Tell us about your project →](https://13node.com/)

## Getting started

Open [GitHub Releases](https://github.com/13Node/deepdive/releases) and look under **Assets**. Each desktop package includes the engine. **You don't need Rust or a compiler to run Deepdive.** If the file for your platform is missing, a build hasn't been published yet. The source archives are for developers.

| Platform | Download | Launch |
| --- | --- | --- |
| macOS 14+ · Apple Silicon | `Deepdive-macos-arm64.zip` | Unzip, move `Deepdive.app` to Applications and open it. |
| Windows x64 | `Deepdive-windows-x64.zip` | Extract the whole folder and open `Deepdive.exe`. |
| Linux x64 · glibc 2.35+ | `Deepdive-linux-x64.tar.gz` | Extract the folder and run `./Deepdive` inside it. |

Check your download against its separate `.sha256` file. Gatekeeper may block ad hoc Mac builds. Windows may warn about unsigned executables.

### macOS

Click the two arrows in the menu bar. Open **Settings** (Ajustes) to select your provider and interface language. The panel supports English, Spanish and Portuguese.

To test vision, activate another app, return to Deepdive and select **Inspect window**. Enable window sharing first if needed. Grant **Screen Recording** for capture and **Accessibility** for actions. You can chat by text without either permission.

### Local dictation

All three desktop packages include [TinyASR](https://github.com/dkaraush/tinyasr) and the models for English, Spanish and Portuguese. Dictation works offline. Allow microphone access when prompted. Recording stops after one minute. Review the transcript before sending it to your selected provider.

- **macOS** uses the panel language. Click the microphone to start and click again to finish. Audio is processed in a temporary folder.
- **Windows and Linux** let you choose the speech language independently. Select **Dictar con TinyASR**, then **Terminar dictado** to transcribe or **Cancelar** to discard. Audio stays in memory. Keep the `Resources` folder next to the engine. Linux requires the ALSA runtime and a working default input device.

For optional **Whisper on macOS**, install [whisper.cpp](https://github.com/ggml-org/whisper.cpp) with `brew install whisper-cpp`. Choose **Settings → Local dictation → Whisper** and select a multilingual GGML model such as `ggml-large-v3-turbo-q5_0.bin`, or set `DEEPDIVE_WHISPER_MODEL`. Deepdive remembers your choice.

### Windows and Linux

Keep both executables together. Choose **Dar una orden…** in the tray. The portable panel uses OpenGL, starts in text mode and currently has a Spanish interface.

| Environment | Capture and control |
| --- | --- |
| Windows | PowerShell captures the primary display. Elevated apps may restrict input. |
| Linux with X11 | Install ImageMagick for screenshots. Use a single display for clicks. |
| Linux with Wayland | Install `grim` on supported compositors. Input control is disabled. |

The Linux tray requires StatusNotifierItem support. GNOME may need an extension. The launcher uses `zenity` to report startup errors. Interactive testing on Windows and Linux is pending.

## Choose a model

Each panel session starts with Ollama. Switch providers in Settings on Mac or use the portable panel's provider selector. The native Mac app remembers each model ID. Cloud providers work without installing Ollama.

| Provider | Setup |
| --- | --- |
| Ollama | Install [Ollama](https://ollama.com/download) and run `ollama pull gemma4:e4b`. Enter a local model name in the panel to switch. |
| ChatGPT | Select **Continue with ChatGPT**, [authorize plan access](https://developers.openai.com/siwc/token-sharing-open-source/sign-in) in your browser and return to the panel. Leave the model blank to use the first available model on your plan. |
| OpenAI API | Enter an [OpenAI key](https://developers.openai.com/api/docs/quickstart) or set `OPENAI_API_KEY`. |
| Claude | Enter an [Anthropic key](https://platform.claude.com/) or set `ANTHROPIC_API_KEY`. |
| DeepSeek | Enter a key or set `DEEPSEEK_API_KEY`. The default is [deepseek-flash](https://api-docs.deepseek.com/guides/vision/). |

For vision, choose a model with image support on your account. API usage may incur charges. If ChatGPT denies plan access, Deepdive reports the error and keeps your selected provider.

### Optional configuration

Copy [.env.example](.env.example) to `.env` and fill in only the values you need. The panel's Ollama model overrides `DEEPDIVE_MODEL` and the [example profile](config.example.toml). The engine accepts a loopback HTTP address for Ollama, such as `http://127.0.0.1:11434`.

| Platform | Where to put `.env` |
| --- | --- |
| macOS | Project root when running from `build/`, otherwise `~/.config/deepdive/.env`. |
| Windows | `%APPDATA%/Deepdive/.env` or beside the executables. |
| Linux | `$XDG_CONFIG_HOME/deepdive/.env` (defaults to `~/.config/deepdive/.env`) or beside the executables. |

## Privacy and permissions

- **Text** goes to your selected provider when you send it. Review dictated or typed text for sensitive information.
- **Screenshots** start disabled when you switch to a cloud provider. Enabling them shares the window and its title on Mac or the desktop on the portable panel. With Ollama, the native Mac app includes the window by default. Turn off **Include window with Ollama** for text chat. On the portable panel use **Incluir captura**.
- **Actions** require your approval. Check the target window and focused field before confirming. You can stop a request or cancel the proposal. Inspection is read-only.
- **API keys** entered in the panel are temporary. Local `.env` files store secrets in plain text and are excluded from Git.
- **ChatGPT** supports one account per local profile. Tokens are stored unencrypted in `Deepdive/auth/chatgpt.json` in your local app data directory. File permissions are `0600` on macOS and Linux. Windows inherits directory permissions. Signing out attempts revocation and removes local tokens while retaining the client registration. If revocation fails, disconnect Deepdive in ChatGPT settings.

## Development

To build from source, install [stable Rust](https://rustup.rs/) and run commands from the project root.

- **macOS 14+** requires Xcode Command Line Tools. Run `./build.sh` and open `build/Deepdive.app`. The first build downloads about 33 MiB of compressed speech models. [The download script](scripts/voice.py) verifies SHA-256 hashes and caches the files under `build/voice/`.
- **Windows** requires MSVC. **Debian and Ubuntu** require `build-essential`, `pkg-config`, `libasound2-dev` and `libxkbcommon-dev`. Run `cargo build --release --locked --manifest-path engine/Cargo.toml --features tray --bins`. Run `python scripts/voice.py engine/target/release/Resources` to install the speech models. Open `deepdive-tray` or `deepdive-tray.exe` in `engine/target/release/`.

The [Rust engine](engine/src/main.rs) communicates with the [SwiftUI panel](App.swift) and [portable egui panel](engine/src/bin/panel/mod.rs) using newline-delimited JSON. A streamed response contains incremental `delta` events followed by the full `text` event. Replace the partial text with that final value.

```sh
cargo fmt --manifest-path engine/Cargo.toml --check
cargo test --locked --manifest-path engine/Cargo.toml --features tray --bins
cargo clippy --locked --manifest-path engine/Cargo.toml --features tray --bins -- -D warnings
```

To test the portable panel on Mac, run `cargo build --locked --manifest-path engine/Cargo.toml --features tray --bins`, run `python3 scripts/voice.py engine/target/debug/Resources` and launch `engine/target/debug/deepdive-tray`. [CI](.github/workflows/engine.yml) tests the Rust binaries on all three platforms and builds the native Mac app.

The Mac build replaces `build/Deepdive.app` and uses ad hoc signing by default. Quit the old instance and reopen the new one. macOS may request permissions again. For notarization, set `DEEPDIVE_SIGN_IDENTITY` to a Developer ID Application certificate and `DEEPDIVE_NOTARY_PROFILE` to a Keychain profile for `notarytool`.

## Publishing releases

Enable GitHub Actions for the application repository and allow the official GitHub actions used in [Desktop packages](.github/workflows/packages.yml). The publish job uses the automatic `GITHUB_TOKEN` with `contents: write`. No personal token or model API key is needed. Restrict creation of version tags to trusted maintainers.

1. For a dry run, put the workflow on the default branch and select **Actions → Desktop packages → Run workflow**. Download and test the three artifacts. Manual runs never publish.
2. To publish, push a new tag on the tested revision. Use `v0.5.1-rc.1` for a public prerelease or `v0.5.1` for a stable release. These are examples. Use a fresh version and let the workflow create the release.
3. Each runner tests the code, builds its package and loads all three speech languages from the extracted archive. After all runners pass, the publish job checks all three SHA-256 files and creates one GitHub Release with six assets and generated notes.
4. Check **Releases**. If a job fails, inspect the logs and any draft before retrying. The workflow never overwrites an existing release.

The default workflow uses ad hoc signing on macOS and unsigned binaries on Windows. Verify signing requirements and third-party notices before distributing a release.

See [Contributing](CONTRIBUTING.md) and [Security](SECURITY.md).

## License and credits

Deepdive is licensed under the [GNU Affero General Public License, version 3 only](LICENSE) (`AGPL-3.0-only`). Keep the license and provide corresponding source when distributing modified versions. If users interact with your modified version over a network, prominently offer them free access to its corresponding source. You can make private changes without publishing them.

[DeskDive](https://github.com/lymvista/DeskDive) inspired this project. Third-party components retain their own licenses. See [NOTICE](NOTICE).

**Built by [13Node.com](https://13node.com/)** · Web design and custom software development in Madrid and Tenerife.
