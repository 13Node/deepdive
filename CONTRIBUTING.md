# Contributing to Deepdive

When reporting a bug, include your operating system, app version, panel, steps to reproduce, expected result and actual result. Replace private information with sample data. Report vulnerabilities through the [security policy](SECURITY.md).

Keep each pull request focused on one change. Describe what you tested and on which platforms. For interface changes, check light and dark themes, long translations and the panel size with settings expanded. Use fictional data in screenshots.

## Before submitting

- Run the [local checks](README.md#development). Automated tests must work without real accounts.
- For protocol changes, check both the SwiftUI and portable panels. Preserve explicit action approval and control over screenshot sharing. Test cancellation, partial responses and errors.
- For dictation changes, test each supported language with non-sensitive audio and verify that transcription waits for the user to send the text.
- Document new configuration in `.env.example` without private values. Update `engine/Cargo.lock` when dependencies change.
- Include attribution and license terms for third-party material. Keep model weights and recordings out of the repository.

Contributions are licensed under the [GNU AGPL version 3 only](LICENSE).
