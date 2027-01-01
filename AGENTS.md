# Guide for maintainers and coding agents

Facts that are easy to forget. For setup and checks see [README](README.md#development). For pull requests see [CONTRIBUTING](CONTRIBUTING.md).

## Ground rules

- The maintainer handles Git. Agents may run `git status`, `git diff` and `git log`, but must not commit, tag, push or change branches. Finish by listing the changed files and what is left to push.
- This repository is public. Keep keys, personal paths and real screenshots out of it.
- Never run an action without the user's approval, and never let a reply claim an action that did not happen.

## Changing the version

Change all of these together. The example uses `0.5.1`.

| File | What to change | Where it shows |
| --- | --- | --- |
| `Info.plist` | `CFBundleShortVersionString` → `0.5.1` | Mac panel and Finder |
| `Info.plist` | `CFBundleVersion` → previous number + 1 | Mac build number |
| `engine/Cargo.toml` | `version` under `[package]` | `deepdive-engine --version` |
| `engine/Cargo.lock` | `version` under `name = "deepdive-engine"` only | Required by `--locked` |
| `README.md` | Example tags in "Publishing releases" | Documentation |

Do not replace the number across the whole `Cargo.lock`: other packages can share it.

On a tagged release, GitHub Actions sets `DEEPDIVE_VERSION` from the tag. It overrides the short version and the engine version, but not `CFBundleVersion` or the files in the repository. If the files are not updated, the release looks right while local builds still show the old version. This happened with v0.5.0, when local builds said 0.4.3.

Check the result after building:

```sh
plutil -extract CFBundleShortVersionString raw build/Deepdive.app/Contents/Info.plist
build/Deepdive.app/Contents/Helpers/deepdive-engine --version
```

## Releasing

1. Update the version, run the [local checks](README.md#development) and `./build.sh`.
2. The maintainer commits, pushes and then pushes a new tag such as `v0.5.1`.
3. [packages.yml](.github/workflows/packages.yml) builds, tests and publishes the three packages. It never overwrites a release, so a fix needs a new version.
4. Check that the release has six files: three packages and their `.sha256`.

Screenshots show the version in the panel. Retake any published ones that should match the release.

## Installing a local Mac build

`./build.sh` only writes `build/Deepdive.app`. It does not install or update the copy in Applications. Quit Deepdive, then run:

```sh
rm -rf /Applications/Deepdive.app && ditto build/Deepdive.app /Applications/Deepdive.app && open /Applications/Deepdive.app
```

- **Permissions:** without a Developer ID signature, a new build can lose Screen Recording and Accessibility even if their switches look on. In System Settings → Privacy & Security, remove Deepdive with "−" from both lists, add it again from Applications and restart it.
- **Settings:** the app reads `.env` from the project root only when it runs from `build/`. Installed copies read `~/.config/deepdive/.env`.
- **Identity:** keep the bundle identifier `com.danilo.escritorio` and the executable name `DaniloEscritorio`. macOS permissions and the packaging script depend on them.

## Where things are

| To change | Edit |
| --- | --- |
| Mac panel and menu bar | `App.swift` |
| Mac request flow, timeouts and notices | `Engine.swift` |
| Mac window capture and clicks | `MacDesktop.swift` |
| Mac dictation | `Dictation.swift` |
| Mac texts and translations | `Language.swift`. The Spanish text is the key, so change it there and wherever it is used. |
| Model instructions, providers and requests | `engine/src/models.rs` |
| Engine protocol | `engine/src/main.rs`. Check both panels. |
| Windows and Linux panel | `engine/src/bin/panel/mod.rs` |
| Windows and Linux tray | `engine/src/bin/tray.rs` |
| Windows and Linux capture and actions | `engine/src/desktop.rs` |
| Files allowed in each package | `scripts/package.py`. New bundle files must be listed there. |
| Speech models and checksums | `scripts/voice.py` |

The website is in a separate repository and does not show a version number.

## Testing model instructions

Automated tests do not cover what a model replies. After editing the instructions in `engine/src/models.rs`, try action requests in Spanish, English and Portuguese, with and without a capture:

- **Without a capture:** the reply must say the action was not done.
- **With a capture:** a visible target must lead to an approval request, and a missing one must not.
