This is an unofficial fork and is not affiliated with, endorsed by, or maintained by any contributors of Sue.

This fork also deviates from the original project's intended purpose to better suit my personal needs. I intend to make my modifications publicly available in the hope that it may benefit the upstream project and its community.

You need to add glb/gltf 3d models manually, it is required that you download the human.glb (which I had released as CC0 separately from this software's Sayn license) from assets/human.glb and import it yourself, i had modelled it myself so i had made it so it is by far the best you could use. // TO-DO: make a proper README

Use your preferred language by importing an .ftl file from https://github.com/kurohe/auropulsar/tree/languages

Why bridges and not ARENA: ARENA spaghetti-fies things together, having to edit other parts of the project to make things work. It is better to use bridges, like so: for save files, make a file for each app (.auropaint, .aurowrite) that then gets put together into a .auro, which is just a ZIP with a different name.
this structure is easily expandable and modular.

# Auro artistic studio(sue fork - sayn license) WIP

> 

## Crate map

| Crate | Role | Key types |
| --- | --- | --- |
| [`sue-core`](crates/sue-core) | The backbone: arena, stable ids, entities, open components, relations, values, units, color, time, undo tree, `.sue` file, format and operator registries, presets, jobs | `Arena`, `Entity`, `EntityId`, `ComponentRegistry`, `RelationStore`, `Value`, `Quantity`, `Color`, `Time`, `UndoStack`, `SueFile`, `FormatRegistry`, `OperatorRegistry`, `JobPool` |
| [`sue-model`](crates/sue-model) | Shared data models every feature can read | `TextMarks`, `Table`, `Animation`, `Sequence`, `Notes`, `NodeGraph`, `Geometry`, `Transform`, `PageLayout`, `picture`, `BlendMode`, `Encoded` |
| [`sue-platform`](crates/sue-platform) | The only place OS-specific code may live: hosts, the egui window and frame pacing, GPU choice, painting, audio output, clipboard, dialogs | `PlatformHost`, `DesktopHost`, `run_desktop`, `FramePacing`, `EguiPainter`, `TextureUpload`, `AudioOutput`; its small crates `sue-android`, `sue-ios` and `sue-wayland` hold the only audited `unsafe` |
| [`sue-lang`](crates/sue-lang) | Every string people read, English first, in every language Sue speaks | `tr!` |
| [`sue-rice`](crates/sue-rice) | `.suerice` parser, Settings descriptors, monochrome presets, migration, hardware profiles | `RiceSchema`, `RiceParameter`, `SetRiceValues`, `ThemePreset`, `migrate`, `HardwareProfile` |
| [`sue-io`](crates/sue-io) | Magic-byte sniffer, JPEG XL, PNG, JPEG and audio codecs, every format handler, ingest, tile cache, byte map | `sniff_stream`, `formats`, `ingest_bytes`, `NativeJxlPipeline`, `decode_audio`, `encode_jpeg`, `TileCache` |
| [`sue-pkg`](crates/sue-pkg) | Content-addressed packages, Ed25519 trust, resolver, atomic generations | `PackageManifest`, `ContentHash`, `TrustStore`, `PackageIndex`, `resolve`, `AtomicUpdater` |
| [`sue-wm`](crates/sue-wm) | The shell: the Hub with its pins, the top bar with the Sue button and menus, studios and tools, palette, springs, theme | `SueApplet`, `Launchpad`, `Shell`, `MenuBar`, `DockLayout`, `SpringDamper`, `Typing`, `Transport` |
| [`sue-picture`](crates/sue-picture) | The picture engine every studio uses: layered pictures, compositing, the brush engine, selections, fills, filters, transforms, animation; no interface of its own | `doc`, `Compositor`, `Stroke`, `Selection`, `Filter` |
| [`sue-paint`](crates/sue-paint) | Sue Paint: the painting studio (canvas, palettes, tools and commands) on the picture engine | `SuePaint` |
| [`sue-type`](crates/sue-type) | Typography for every studio that sets text: paragraph styles, the rich text editor, page layout and typesetting | `Editor`, `StyleSheet`, `PageSetup` |
| [`sue-writer`](crates/sue-writer) | Sue Writer: the writing and publishing studio | `SueWriter` |
| [`bins/sue`](bins/sue) | The executable: runtime, built-in applets, self-check, snapshots | `Engine`, `Runtime` |

```
bins/sue      ──► every crate below                                        + egui
sue-writer    ──► sue-picture, sue-type, sue-wm, sue-io, sue-model, sue-rice, sue-lang, sue-platform, sue-core
sue-paint     ──► sue-picture, sue-type, sue-wm, sue-ai, sue-io, sue-model, sue-rice, sue-lang, sue-platform, sue-core
sue-picture   ──► sue-type, sue-io, sue-model, sue-lang, sue-platform, sue-core
sue-type      ──► sue-wm, sue-io, sue-model, sue-lang, sue-platform, sue-core
sue-wm        ──► sue-rice, sue-model, sue-lang, sue-platform, sue-core   + egui
sue-ai        ──► sue-platform, sue-core                                   + tract-onnx
sue-rice      ──► sue-platform, sue-core
sue-io        ──► sue-model, sue-core          + jxl-oxide, zune-*, jpeg-encoder, symphonia, image, flacenc
sue-model     ──► sue-core
sue-pkg       ──► sha2, ed25519-dalek, semver   (no engine crates)
sue-lang      ──► fluent-bundle, fluent-syntax   (no engine crates)
sue-core      ──► nothing                        (leaf)
sue-platform  ──► sue-ios, sue-wayland          + winit, wgpu, egui, egui-winit, egui-wgpu, arboard, cpal, rfd, x11rb, wayland-client
```

## 

## Quick start

```
cargo run -p sue
cargo run -p sue -- --self-check
cargo run -p sue -- --snapshot target/snapshots
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

`cargo run -p sue` opens the window, titled `Sue`. 

## License

Sue is under the **Sayn License** ([`LICENSE`](LICENSE)). It is the MIT License with one more condition, so please read it before you use Sue:

1. Keep the copyright notice and the license text in every copy or substantial portion of Sue, as with MIT.
2. **Any distribution, modification or project that uses Sue must include the exact string** **`Sayn was here`** **in at least one file.** A line in your README or your own license file is enough.

Contributions to this repository are made under the same license.

Sue is built on open source libraries, each under its own license (`deny.toml` lists the ones allowed). This software is based in part on the work of the Independent JPEG Group.
