# Fluent Spanish

A macOS desktop app for learning Spanish through timed captions. The prototype grew out of studying Spanish-language sermons: instead of reading a whole transcript at once, the learner can advance through small phrases, optionally listen at the matching point in the audio, and review new vocabulary later.

## Screenshots

Browser previews of the Study and Flashcards screens using an original sample lesson and example translations. No live services are connected in these previews.

![Fluent Spanish lesson view with a highlighted word and its contextual translation](docs/screenshots/study-preview.png)

![Fluent Spanish flashcard review with the answer revealed and difficulty buttons](docs/screenshots/flashcards-preview.png)

## Try it

1. Set up macOS development prerequisites from the [Tauri guide](https://v2.tauri.app/start/prerequisites/), including Node.js, Rust, and the Xcode command-line tools.
2. Run `npm ci`, then `npm run tauri dev`.
3. Open **Library → Try sample lesson**. The original Spanish sample text works without audio, downloads, or an API key. Use **Play** or **Next** to practice phrase by phrase.

```sh
npm ci
npm run tauri dev
```

## Optional features

- **Bring your own media.** For online import, install `yt-dlp`, FFmpeg, and a supported JavaScript runtime such as Deno. Use **Add from link** for a recording you have permission to download that provides Spanish captions. Audio sync uses those captions; the app does not generate them from speech.
- **Look up words in context.** Add an Anthropic API key in Settings to enable Claude lookups and flashcard creation. The word and surrounding phrase are sent to Anthropic for this feature; other study features can work without it. The prototype stores the key in its local SQLite database, not in an OS keychain. Use a dedicated, revocable key if you test this integration.
- **Check a source each week.** The source is blank by default. Optionally configure a channel or playlist and explicitly turn on the macOS LaunchAgent in Settings. Turn it off from Settings before removing a build that installed it.

## Under the hood

- React and TypeScript for the study, library, flashcard, and settings views.
- Rust and Tauri commands for ingestion, optional translation, and local file access.
- A JSON3/WebVTT parser converts captions into timed study phrases; SQLite stores settings, saved items, and spaced-repetition state.

`npm run build` checks TypeScript and bundles the frontend. After that, `cargo test --locked --manifest-path src-tauri/Cargo.toml` runs the Rust tests. `npm run tauri build` builds the native app.

This public snapshot has a separate app identifier and data directory from the original. It contains no sermons, downloaded recordings, user database, API keys, or repository history.
