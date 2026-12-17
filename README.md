# YT Music Rust (`ytm-rs`)

A pure-Rust YouTube Music client ported to Android (`arm64-v8a`, `x86_64`, `armeabi-v7a`) with an iOS-inspired `egui` + `wgpu` interface, `GameActivity` Kotlin host bridge, 10-band EQ & audio DSP, and 16 KB ELF page-size support.

## Highlights

- **iOS-Inspired Mobile UI (`ytm-app`)**:
  - Edge-to-edge frosted bottom tab bar, floating frosted Mini-Player with bottom progress bar, collapsing frosted inline header bar with `‹ Back` and left-edge swipe back, Large Titles, `insetGrouped` settings & track cards, borderless artwork cards, and bottom-up modal sheets (`Track Actions`, `Equalizer`, `Speed & Reverb`, `Speakers / Cast`, `Recognize Song`, `Jam Together`, `Transfer`, `Account / Sign-In`).
  - Animated `wgpu` Kawarp shader backdrop, 30 built-in themes, 10 switchable Android app icons, and 22 localized UI bundles (`ar`, `de`, `en`, `es`, `fr`, `he`, `hi`, `id`, `it`, `ja`, `ko`, `nl`, `pl`, `pt-BR`, `pt-PT`, `ru`, `th`, `tr`, `uk`, `vi`, `zh-CN`, `zh-TW`).
- **Audio Engine & Streaming (`ytm-core`)**:
  - InnerTube resolution (`IOS_PRODUCER`, `IOS`, `ANDROID_VR`, `WEB_REMIX` + QuickJS cipher solver), HLS & range streaming, Symphonia AAC/M4A/WebM + `rusty-opus` decoding, and AAudio playback via `cpal`.
  - 10-band RBJ peaking equalizer + 10 presets, speed/pitch transpose, reverb (`Room`, `Hall`, `Big Hall`), loudness normalization (`Off`, `-14 LUFS`, `-20 LUFS`), headphone crossfeed, mono downmix, stereo balance, and A-B loop.
  - Synced LRC / TTML lyrics, SponsorBlock segment skipping, Shazam acoustic signature song recognition, Last.fm & ListenBrainz scrobbling, Spotify playlist import, offline downloads, mDNS Cast discovery, and local LAN remote control server.
- **Android Integration (`ytm-android` + Kotlin)**:
  - `GameActivity` host (`minSdk 26`, `targetSdk 36`), foreground `MediaPlaybackService` with `MediaSession` lockscreen controls, Android Keystore encrypted cookie/credential vault, `GameTextInput` IME keyboard bridge, and Chrome Custom/WebView sign-in helper.

## Workspace Layout

- `crates/ytm-core`: Networking, InnerTube API, QuickJS challenge solver, Symphonia/Opus/biquad DSP, lyrics, SponsorBlock, Shazam, scrobbling, themes, and localization.
- `crates/ytm-app`: Shared `egui` + `wgpu` application shell, views, widgets, icons, state machine, and platform bridge trait.
- `crates/ytm-android`: Android `cdylib` (`libytm_android.so`) with JNI bridges for media playback, Keystore, soft keyboard IME, safe insets, WebView login, and mic capture.
- `android/`: Gradle Kotlin project (`com.grapedjuice.ytmrs`).
- `assets/`: Embedded themes, Fluent locales, fonts, shaders, and JS cipher bundle.
- `ytm-spec/`: Core parity specification and contract test suite.

## Building & Testing

### Run Rust Tests

```bash
cargo test --workspace
cargo test --manifest-path ytm-spec/Cargo.toml
```

### Build Android APK

Prerequisites: Android NDK (`28.2.13676358` or matching `android/app/build.gradle.kts`), Android SDK (`compileSdk 36`), Java 17, Rust targets (`aarch64-linux-android`, `x86_64-linux-android`, `armv7-linux-androideabi`), and `cargo-ndk`.

```bash
cargo ndk \
  -t arm64-v8a \
  -t x86_64 \
  -t armeabi-v7a \
  -P 26 \
  --link-libcxx-shared \
  -o android/app/src/main/jniLibs \
  build --release -p ytm-android

cd android
./gradlew :app:assembleDebug
```

The assembled APK is written to `android/app/build/outputs/apk/debug/app-debug.apk`.

## Releases

Download the prebuilt universal Android APK (`arm64-v8a`, `x86_64`, `armeabi-v7a`) from [GitHub Releases](../../releases).

## License

MIT — see [Cargo.toml](Cargo.toml).
