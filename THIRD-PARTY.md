# Third-party notices

Tamatisi itself is licensed under the MIT License (see [LICENSE](LICENSE)). This file covers the third-party material the repository bundles: the fonts in `assets/fonts/` and the Rust crates resolved in `Cargo.lock`.

Snapshot: **2026-12-04**, `Cargo.lock` SHA-256 `bf9e1d8decf798cbe80d6970bed072bca0eaabcd5eb95e3eba48b8e1b09df9b2`. `cargo metadata` reported **403 packages**: the first-party `tamatisi` 0.2.0 package (MIT) and **402 dependencies**. Every dependency has a non-empty `license` field in its metadata; **none lacks a licence field**.

## Fonts

Licence names and copyright lines below are quoted from the `LICENSE-*.txt` files in `assets/fonts/`; the font files' own `name` tables also reference the SIL OFL (the licence text or its URL). Six fonts are embedded in the binary. Three further fonts (Inter and JetBrains Mono) shipped in 0.1.0 but were deleted for 0.2.0; they are not embedded, not referenced by `include_bytes!`, and **not shipped in 0.2.0**. Their rows and the two licence files are kept for history only.

| Font file | Family / face | Licence | Copyright (verbatim) | Licence file | Status |
|---|---|---|---|---|---|
| `Gaegu-Bold.ttf` | Gaegu Bold | SIL OFL 1.1 | `Copyright 2018 The Gaegu Project Authors` | `assets/fonts/LICENSE-Gaegu.txt` | embedded |
| `Montserrat-ExtraBold.ttf` | Montserrat ExtraBold | SIL OFL 1.1 | `Copyright 2024 The Montserrat.Git Project Authors (https://github.com/JulietaUla/Montserrat.git)` | `assets/fonts/LICENSE-Montserrat.txt` | embedded |
| `NunitoSans-Regular.ttf` | Nunito Sans Regular | SIL OFL 1.1 | `Copyright 2016 The Nunito Sans Project Authors (https://github.com/Fonthausen/NunitoSans)` | `assets/fonts/LICENSE-Nunito-Sans.txt` | embedded |
| `NunitoSans-Medium.ttf` | Nunito Sans Medium | SIL OFL 1.1 | `Copyright 2016 The Nunito Sans Project Authors (https://github.com/Fonthausen/NunitoSans)` | `assets/fonts/LICENSE-Nunito-Sans.txt` | embedded |
| `NunitoSans-SemiBold.ttf` | Nunito Sans SemiBold | SIL OFL 1.1 | `Copyright 2016 The Nunito Sans Project Authors (https://github.com/Fonthausen/NunitoSans)` | `assets/fonts/LICENSE-Nunito-Sans.txt` | embedded |
| `NunitoSans-Bold.ttf` | Nunito Sans Bold | SIL OFL 1.1 | `Copyright 2016 The Nunito Sans Project Authors (https://github.com/Fonthausen/NunitoSans)` | `assets/fonts/LICENSE-Nunito-Sans.txt` | embedded |
| `Inter-Regular.ttf` | Inter Regular | SIL OFL 1.1 | `Copyright 2016 The Inter Project Authors (https://github.com/rsms/inter) Inter-Italic[opsz,wght].ttf: Copyright 2016 The Inter Project Authors (https://github.com/rsms/inter)` | `assets/fonts/LICENSE-Inter.txt` (removed with it) | shipped in 0.1.0; deleted for 0.2.0; not embedded, not shipped |
| `Inter-SemiBold.ttf` | Inter SemiBold | SIL OFL 1.1 | `Copyright 2016 The Inter Project Authors (https://github.com/rsms/inter) Inter-Italic[opsz,wght].ttf: Copyright 2016 The Inter Project Authors (https://github.com/rsms/inter)` | `assets/fonts/LICENSE-Inter.txt` (removed with it) | shipped in 0.1.0; deleted for 0.2.0; not embedded, not shipped |
| `JetBrainsMono-SemiBold.ttf` | JetBrains Mono SemiBold | SIL OFL 1.1 | `Copyright 2020 The JetBrains Mono Project Authors (https://github.com/JetBrains/JetBrainsMono) JetBrainsMono-Italic[wght].ttf: Copyright 2020 The JetBrains Mono Project Authors (https://github.com/JetBrains/JetBrainsMono)` | `assets/fonts/LICENSE-JetBrains-Mono.txt` (removed with it) | shipped in 0.1.0; deleted for 0.2.0; not embedded, not shipped |

Licence texts: `assets/fonts/LICENSE-Gaegu.txt`, `assets/fonts/LICENSE-Montserrat.txt`, `assets/fonts/LICENSE-Nunito-Sans.txt`. The `LICENSE-Inter.txt` and `LICENSE-JetBrains-Mono.txt` texts shipped in 0.1.0 and were deleted for 0.2.0. All five are the SIL Open Font License 1.1.

## Rust dependencies

The 402 dependencies fall into **30 distinct licence-field strings**. The tables reproduce each crate's `license` field exactly as published; some crates use the deprecated slash form (`MIT/Apache-2.0`) and some use SPDX `OR`, and both are shown as-is. `Repository` comes from the crate's `repository` metadata; all 402 had one.

Crates using a compound expression (for example `MIT OR Apache-2.0`) are listed under that whole expression, not split into separate groups. Groups with more than 10 crates are collapsed.

### Crates with no licence field

**None.** Every one of the 402 dependencies declared a licence in `cargo metadata`. No crate relied on `license_file` instead of `license`.

### `MIT OR Apache-2.0` (179 crates)

<details>
<summary>Show 179 crates</summary>

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `accesskit` | 0.25.2 | `MIT OR Apache-2.0` | https://github.com/AccessKit/accesskit |
| `accesskit_atspi_common` | 0.21.1 | `MIT OR Apache-2.0` | https://github.com/AccessKit/accesskit |
| `accesskit_consumer` | 0.39.2 | `MIT OR Apache-2.0` | https://github.com/AccessKit/accesskit |
| `accesskit_ios` | 0.2.2 | `MIT OR Apache-2.0` | https://github.com/AccessKit/accesskit |
| `accesskit_macos` | 0.27.2 | `MIT OR Apache-2.0` | https://github.com/AccessKit/accesskit |
| `accesskit_unix` | 0.24.1 | `MIT OR Apache-2.0` | https://github.com/AccessKit/accesskit |
| `accesskit_windows` | 0.35.2 | `MIT OR Apache-2.0` | https://github.com/AccessKit/accesskit |
| `ahash` | 0.8.12 | `MIT OR Apache-2.0` | https://github.com/tkaitchuck/ahash |
| `android-activity` | 0.6.1 | `MIT OR Apache-2.0` | https://github.com/rust-mobile/android-activity |
| `android_system_properties` | 0.1.6 | `MIT OR Apache-2.0` | https://github.com/nical/android_system_properties |
| `arc-swap` | 1.9.5 | `MIT OR Apache-2.0` | https://github.com/vorner/arc-swap |
| `arrayvec` | 0.7.8 | `MIT OR Apache-2.0` | https://github.com/bluss/arrayvec |
| `as-raw-xcb-connection` | 1.0.1 | `MIT OR Apache-2.0` | https://github.com/psychon/as-raw-xcb-connection |
| `async-broadcast` | 0.7.2 | `MIT OR Apache-2.0` | https://github.com/smol-rs/async-broadcast |
| `async-recursion` | 1.2.0 | `MIT OR Apache-2.0` | https://github.com/dcchut/async-recursion |
| `async-trait` | 0.1.92 | `MIT OR Apache-2.0` | https://github.com/dtolnay/async-trait |
| `bitflags` | 2.13.2 | `MIT OR Apache-2.0` | https://github.com/bitflags/bitflags |
| `bumpalo` | 3.20.4 | `MIT OR Apache-2.0` | https://github.com/fitzgen/bumpalo |
| `cc` | 1.11.2 | `MIT OR Apache-2.0` | https://github.com/rust-lang/cc-rs |
| `cfg-if` | 1.0.5 | `MIT OR Apache-2.0` | https://github.com/rust-lang/cfg-if |
| `chrono` | 0.4.45 | `MIT OR Apache-2.0` | https://github.com/chronotope/chrono |
| `core-foundation` | 0.9.4 | `MIT OR Apache-2.0` | https://github.com/servo/core-foundation-rs |
| `core-foundation-sys` | 0.8.7 | `MIT OR Apache-2.0` | https://github.com/servo/core-foundation-rs |
| `core-graphics` | 0.23.2 | `MIT OR Apache-2.0` | https://github.com/servo/core-foundation-rs |
| `core-graphics-types` | 0.1.3 | `MIT OR Apache-2.0` | https://github.com/servo/core-foundation-rs |
| `crc32fast` | 1.5.5 | `MIT OR Apache-2.0` | https://github.com/srijs/rust-crc32fast |
| `crossbeam-channel` | 0.5.17 | `MIT OR Apache-2.0` | https://github.com/crossbeam-rs/crossbeam |
| `crossbeam-queue` | 0.3.14 | `MIT OR Apache-2.0` | https://github.com/crossbeam-rs/crossbeam |
| `crossbeam-utils` | 0.8.23 | `MIT OR Apache-2.0` | https://github.com/crossbeam-rs/crossbeam |
| `dasp_sample` | 0.11.0 | `MIT OR Apache-2.0` | https://github.com/rustaudio/sample.git |
| `data-url` | 0.3.2 | `MIT OR Apache-2.0` | https://github.com/servo/rust-url |
| `dirs` | 6.0.0 | `MIT OR Apache-2.0` | https://github.com/soc/dirs-rs |
| `dirs-sys` | 0.5.0 | `MIT OR Apache-2.0` | https://github.com/dirs-dev/dirs-sys-rs |
| `document-features` | 0.2.12 | `MIT OR Apache-2.0` | https://github.com/slint-ui/document-features |
| `ecolor` | 0.37.0 | `MIT OR Apache-2.0` | https://github.com/emilk/egui |
| `eframe` | 0.37.0 | `MIT OR Apache-2.0` | https://github.com/emilk/egui/tree/main/crates/eframe |
| `egui` | 0.37.0 | `MIT OR Apache-2.0` | https://github.com/emilk/egui |
| `egui-wgpu` | 0.37.0 | `MIT OR Apache-2.0` | https://github.com/emilk/egui/tree/main/crates/egui-wgpu |
| `egui-winit` | 0.37.0 | `MIT OR Apache-2.0` | https://github.com/emilk/egui/tree/main/crates/egui-winit |
| `egui_glow` | 0.37.0 | `MIT OR Apache-2.0` | https://github.com/emilk/egui/tree/main/crates/egui_glow |
| `either` | 1.19.0 | `MIT OR Apache-2.0` | https://github.com/rayon-rs/either |
| `emath` | 0.37.0 | `MIT OR Apache-2.0` | https://github.com/emilk/egui/tree/main/crates/emath |
| `enumflags2` | 0.7.12 | `MIT OR Apache-2.0` | https://github.com/meithecatte/enumflags2 |
| `enumflags2_derive` | 0.7.12 | `MIT OR Apache-2.0` | https://github.com/meithecatte/enumflags2 |
| `epaint` | 0.37.0 | `MIT OR Apache-2.0` | https://github.com/emilk/egui/tree/main/crates/epaint |
| `errno` | 0.3.15 | `MIT OR Apache-2.0` | https://github.com/lambda-fairy/rust-errno |
| `euclid` | 0.22.14 | `MIT OR Apache-2.0` | https://github.com/servo/euclid |
| `fdeflate` | 0.3.7 | `MIT OR Apache-2.0` | https://github.com/image-rs/fdeflate |
| `find-msvc-tools` | 0.1.15 | `MIT OR Apache-2.0` | https://github.com/rust-lang/cc-rs |
| `flate2` | 1.1.11 | `MIT OR Apache-2.0` | https://github.com/rust-lang/flate2-rs |
| `font-types` | 0.12.7 | `MIT OR Apache-2.0` | https://github.com/googlefonts/fontations |
| `futures-core` | 0.3.34 | `MIT OR Apache-2.0` | https://github.com/rust-lang/futures-rs |
| `futures-io` | 0.3.34 | `MIT OR Apache-2.0` | https://github.com/rust-lang/futures-rs |
| `futures-macro` | 0.3.34 | `MIT OR Apache-2.0` | https://github.com/rust-lang/futures-rs |
| `futures-task` | 0.3.34 | `MIT OR Apache-2.0` | https://github.com/rust-lang/futures-rs |
| `futures-util` | 0.3.34 | `MIT OR Apache-2.0` | https://github.com/rust-lang/futures-rs |
| `getrandom` | 0.3.4 | `MIT OR Apache-2.0` | https://github.com/rust-random/getrandom |
| `getrandom` | 0.4.3 | `MIT OR Apache-2.0` | https://github.com/rust-random/getrandom |
| `half` | 2.7.1 | `MIT OR Apache-2.0` | https://github.com/VoidStarKat/half-rs |
| `hashbrown` | 0.17.1 | `MIT OR Apache-2.0` | https://github.com/rust-lang/hashbrown |
| `hermit-abi` | 0.5.3 | `MIT OR Apache-2.0` | https://github.com/hermit-os/hermit-rs |
| `hex` | 0.4.3 | `MIT OR Apache-2.0` | https://github.com/KokaKiwi/rust-hex |
| `iana-time-zone` | 0.1.65 | `MIT OR Apache-2.0` | https://github.com/strawlab/iana-time-zone |
| `iana-time-zone-haiku` | 0.1.2 | `MIT OR Apache-2.0` | https://github.com/strawlab/iana-time-zone |
| `image` | 0.25.10 | `MIT OR Apache-2.0` | https://github.com/image-rs/image |
| `itertools` | 0.15.0 | `MIT OR Apache-2.0` | https://github.com/rust-itertools/itertools |
| `itoa` | 1.0.19 | `MIT OR Apache-2.0` | https://github.com/dtolnay/itoa |
| `jni` | 0.22.4 | `MIT OR Apache-2.0` | https://github.com/jni-rs/jni-rs |
| `jni-macros` | 0.22.4 | `MIT OR Apache-2.0` | https://github.com/jni-rs/jni-rs |
| `jni-sys` | 0.3.1 | `MIT OR Apache-2.0` | https://github.com/jni-rs/jni-sys |
| `jni-sys` | 0.4.1 | `MIT OR Apache-2.0` | https://github.com/jni-rs/jni-sys |
| `jni-sys-macros` | 0.4.1 | `MIT OR Apache-2.0` | https://github.com/jni-rs/jni-sys |
| `jobserver` | 0.1.35 | `MIT OR Apache-2.0` | https://github.com/rust-lang/jobserver-rs |
| `js-sys` | 0.3.107 | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys |
| `keyboard-types` | 0.8.3 | `MIT OR Apache-2.0` | https://github.com/rust-windowing/keyboard-types |
| `lazy_static` | 1.5.1 | `MIT OR Apache-2.0` | https://github.com/rust-lang-nursery/lazy-static.rs |
| `libc` | 0.2.191 | `MIT OR Apache-2.0` | https://github.com/rust-lang/libc |
| `litrs` | 1.0.1 | `MIT OR Apache-2.0` | https://github.com/LukasKalbertodt/litrs |
| `lock_api` | 0.4.14 | `MIT OR Apache-2.0` | https://github.com/Amanieu/parking_lot |
| `log` | 0.4.35 | `MIT OR Apache-2.0` | https://github.com/rust-lang/log |
| `memmap2` | 0.9.12 | `MIT OR Apache-2.0` | https://github.com/RazrFalcon/memmap2-rs |
| `naga` | 30.0.2 | `MIT OR Apache-2.0` | https://github.com/gfx-rs/wgpu |
| `naga-types` | 30.0.2 | `MIT OR Apache-2.0` | https://github.com/gfx-rs/wgpu |
| `ndk` | 0.9.0 | `MIT OR Apache-2.0` | https://github.com/rust-mobile/ndk |
| `ndk-context` | 0.1.1 | `MIT OR Apache-2.0` | https://github.com/rust-windowing/android-ndk-rs |
| `ndk-sys` | 0.6.0+11769913 | `MIT OR Apache-2.0` | https://github.com/rust-mobile/ndk |
| `num-bigint` | 0.4.8 | `MIT OR Apache-2.0` | https://github.com/rust-num/num-bigint |
| `num-derive` | 0.4.2 | `MIT OR Apache-2.0` | https://github.com/rust-num/num-derive |
| `num-integer` | 0.1.47 | `MIT OR Apache-2.0` | https://github.com/rust-num/num-integer |
| `num-rational` | 0.4.2 | `MIT OR Apache-2.0` | https://github.com/rust-num/num-rational |
| `num-traits` | 0.2.19 | `MIT OR Apache-2.0` | https://github.com/rust-num/num-traits |
| `once_cell` | 1.21.4 | `MIT OR Apache-2.0` | https://github.com/matklad/once_cell |
| `ordered-stream` | 0.2.0 | `MIT OR Apache-2.0` | https://github.com/danieldg/ordered-stream |
| `parking_lot` | 0.12.5 | `MIT OR Apache-2.0` | https://github.com/Amanieu/parking_lot |
| `parking_lot_core` | 0.9.12 | `MIT OR Apache-2.0` | https://github.com/Amanieu/parking_lot |
| `pastey` | 0.2.3 | `MIT OR Apache-2.0` | https://github.com/as1100k/pastey |
| `percent-encoding` | 2.3.2 | `MIT OR Apache-2.0` | https://github.com/servo/rust-url/ |
| `piper` | 0.2.5 | `MIT OR Apache-2.0` | https://github.com/smol-rs/piper |
| `pkg-config` | 0.3.34 | `MIT OR Apache-2.0` | https://github.com/rust-lang/pkg-config-rs |
| `png` | 0.18.1 | `MIT OR Apache-2.0` | https://github.com/image-rs/image-png |
| `polycool` | 0.4.0 | `MIT OR Apache-2.0` | https://github.com/linebender/kurbo |
| `proc-macro-crate` | 3.5.0 | `MIT OR Apache-2.0` | https://github.com/bkchr/proc-macro-crate |
| `proc-macro2` | 1.0.107 | `MIT OR Apache-2.0` | https://github.com/dtolnay/proc-macro2 |
| `profiling` | 1.0.18 | `MIT OR Apache-2.0` | https://github.com/aclysma/profiling |
| `quote` | 1.0.47 | `MIT OR Apache-2.0` | https://github.com/dtolnay/quote |
| `read-fonts` | 0.41.0 | `MIT OR Apache-2.0` | https://github.com/googlefonts/fontations |
| `renderdoc-sys` | 1.1.0 | `MIT OR Apache-2.0` | https://github.com/ebkalderon/renderdoc-rs |
| `rodio` | 0.23.0 | `MIT OR Apache-2.0` | https://github.com/RustAudio/rodio |
| `roxmltree` | 0.21.2 | `MIT OR Apache-2.0` | https://github.com/RazrFalcon/roxmltree |
| `rustc_version` | 0.4.1 | `MIT OR Apache-2.0` | https://github.com/djc/rustc-version-rs |
| `rustversion` | 1.0.23 | `MIT OR Apache-2.0` | https://github.com/dtolnay/rustversion |
| `scopeguard` | 1.2.0 | `MIT OR Apache-2.0` | https://github.com/bluss/scopeguard |
| `semver` | 1.0.28 | `MIT OR Apache-2.0` | https://github.com/dtolnay/semver |
| `serde` | 1.0.229 | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde |
| `serde_core` | 1.0.229 | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde |
| `serde_derive` | 1.0.229 | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde |
| `serde_json` | 1.0.154 | `MIT OR Apache-2.0` | https://github.com/serde-rs/json |
| `serde_repr` | 0.1.21 | `MIT OR Apache-2.0` | https://github.com/dtolnay/serde-repr |
| `shlex` | 2.0.1 | `MIT OR Apache-2.0` | https://github.com/comex/rust-shlex |
| `signal-hook-registry` | 1.4.8 | `MIT OR Apache-2.0` | https://github.com/vorner/signal-hook |
| `simdutf8` | 0.1.5 | `MIT OR Apache-2.0` | https://github.com/rusticstuff/simdutf8 |
| `siphasher` | 1.0.4 | `MIT OR Apache-2.0` | https://github.com/jedisct1/rust-siphash |
| `skrifa` | 0.44.0 | `MIT OR Apache-2.0` | https://github.com/googlefonts/fontations |
| `smallvec` | 1.16.5 | `MIT OR Apache-2.0` | https://github.com/servo/rust-smallvec |
| `smol_str` | 0.2.2 | `MIT OR Apache-2.0` | https://github.com/rust-analyzer/smol_str |
| `socket2` | 0.6.5 | `MIT OR Apache-2.0` | https://github.com/rust-lang/socket2 |
| `static_assertions` | 1.1.0 | `MIT OR Apache-2.0` | https://github.com/nvzqz/static-assertions-rs |
| `syn` | 2.0.119 | `MIT OR Apache-2.0` | https://github.com/dtolnay/syn |
| `syn` | 3.0.10 | `MIT OR Apache-2.0` | https://github.com/dtolnay/syn |
| `tempfile` | 3.27.0 | `MIT OR Apache-2.0` | https://github.com/Stebalien/tempfile |
| `thiserror` | 1.0.69 | `MIT OR Apache-2.0` | https://github.com/dtolnay/thiserror |
| `thiserror` | 2.0.21 | `MIT OR Apache-2.0` | https://github.com/dtolnay/thiserror |
| `thiserror-impl` | 1.0.69 | `MIT OR Apache-2.0` | https://github.com/dtolnay/thiserror |
| `thiserror-impl` | 2.0.21 | `MIT OR Apache-2.0` | https://github.com/dtolnay/thiserror |
| `toml_datetime` | 1.1.3+spec-1.1.0 | `MIT OR Apache-2.0` | https://github.com/toml-rs/toml |
| `toml_edit` | 0.25.19+spec-1.1.0 | `MIT OR Apache-2.0` | https://github.com/toml-rs/toml |
| `toml_parser` | 1.1.5+spec-1.1.0 | `MIT OR Apache-2.0` | https://github.com/toml-rs/toml |
| `unicode-segmentation` | 1.13.3 | `MIT OR Apache-2.0` | https://github.com/unicode-rs/unicode-segmentation |
| `unicode-width` | 0.2.3 | `MIT OR Apache-2.0` | https://github.com/unicode-rs/unicode-width |
| `wasm-bindgen` | 0.2.130 | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen |
| `wasm-bindgen-futures` | 0.4.80 | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/futures |
| `wasm-bindgen-macro` | 0.2.130 | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro |
| `wasm-bindgen-macro-support` | 0.2.130 | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/main/crates/macro-support |
| `wasm-bindgen-shared` | 0.2.130 | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared |
| `web-sys` | 0.3.107 | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/web-sys |
| `web-time` | 1.1.0 | `MIT OR Apache-2.0` | https://github.com/daxpedda/web-time |
| `wgpu` | 30.0.2 | `MIT OR Apache-2.0` | https://github.com/gfx-rs/wgpu |
| `wgpu-core` | 30.0.2 | `MIT OR Apache-2.0` | https://github.com/gfx-rs/wgpu |
| `wgpu-core-deps-windows-linux-android` | 30.0.2 | `MIT OR Apache-2.0` | https://github.com/gfx-rs/wgpu |
| `wgpu-hal` | 30.0.2 | `MIT OR Apache-2.0` | https://github.com/gfx-rs/wgpu |
| `wgpu-naga-bridge` | 30.0.2 | `MIT OR Apache-2.0` | https://github.com/gfx-rs/wgpu |
| `wgpu-types` | 30.0.2 | `MIT OR Apache-2.0` | https://github.com/gfx-rs/wgpu |
| `windows` | 0.62.2 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-collections` | 0.3.2 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-core` | 0.62.2 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-future` | 0.3.2 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-implement` | 0.60.2 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-interface` | 0.59.3 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-link` | 0.2.1 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-numerics` | 0.3.1 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-result` | 0.4.1 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-strings` | 0.5.1 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-sys` | 0.52.0 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-sys` | 0.59.0 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-sys` | 0.61.2 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-targets` | 0.52.6 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-threading` | 0.2.1 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_aarch64_gnullvm` | 0.52.6 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_aarch64_msvc` | 0.52.6 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_i686_gnu` | 0.52.6 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_i686_gnullvm` | 0.52.6 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_i686_msvc` | 0.52.6 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_x86_64_gnu` | 0.52.6 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_x86_64_gnullvm` | 0.52.6 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_x86_64_msvc` | 0.52.6 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `x11rb` | 0.13.2 | `MIT OR Apache-2.0` | https://github.com/psychon/x11rb |
| `x11rb` | 0.14.0 | `MIT OR Apache-2.0` | https://github.com/psychon/x11rb |
| `x11rb-protocol` | 0.13.2 | `MIT OR Apache-2.0` | https://github.com/psychon/x11rb |
| `x11rb-protocol` | 0.14.0 | `MIT OR Apache-2.0` | https://github.com/psychon/x11rb |

</details>

### `MIT` (88 crates)

<details>
<summary>Show 88 crates</summary>

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `alsa-sys` | 0.4.0 | `MIT` | https://github.com/diwic/alsa-sys |
| `android-properties` | 0.2.2 | `MIT` | https://github.com/miklelappo/android-properties |
| `block2` | 0.5.1 | `MIT` | https://github.com/madsmtm/objc2 |
| `block2` | 0.6.2 | `MIT` | https://github.com/madsmtm/objc2 |
| `bytes` | 1.12.1 | `MIT` | https://github.com/tokio-rs/bytes |
| `calloop` | 0.13.0 | `MIT` | https://github.com/Smithay/calloop |
| `calloop-wayland-source` | 0.3.0 | `MIT` | https://github.com/smithay/calloop-wayland-source |
| `cfg_aliases` | 0.2.2 | `MIT` | https://github.com/katharostech/cfg_aliases |
| `combine` | 4.6.9 | `MIT` | https://github.com/Marwes/combine |
| `crunchy` | 0.2.4 | `MIT` | https://github.com/eira-fransham/crunchy |
| `dispatch` | 0.2.0 | `MIT` | http://github.com/SSheldon/rust-dispatch |
| `dlib` | 0.5.3 | `MIT` | https://github.com/elinorbgr/dlib |
| `endi` | 1.1.1 | `MIT` | https://github.com/zeenix/endi |
| `extended` | 0.1.0 | `MIT` | https://github.com/depp/extended-rs |
| `float-cmp` | 0.9.0 | `MIT` | https://github.com/mikedilger/float-cmp |
| `glutin-winit` | 0.5.0 | `MIT` | https://github.com/rust-windowing/glutin |
| `harfrust` | 0.12.0 | `MIT` | https://github.com/harfbuzz/harfrust |
| `imagesize` | 0.15.0 | `MIT` | https://github.com/Roughsketch/imagesize |
| `libm` | 0.2.16 | `MIT` | https://github.com/rust-lang/compiler-builtins |
| `libredox` | 0.1.25 | `MIT` | https://gitlab.redox-os.org/redox-os/libredox.git |
| `memoffset` | 0.9.1 | `MIT` | https://github.com/Gilnaa/memoffset |
| `mio` | 1.2.5 | `MIT` | https://github.com/tokio-rs/mio |
| `objc-sys` | 0.3.5 | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2` | 0.5.3 | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2` | 0.6.5 | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-app-kit` | 0.2.2 | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-cloud-kit` | 0.2.2 | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-contacts` | 0.2.2 | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-core-data` | 0.2.2 | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-core-image` | 0.2.2 | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-core-location` | 0.2.2 | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-encode` | 4.1.0 | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-foundation` | 0.2.2 | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-foundation` | 0.3.2 | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-link-presentation` | 0.2.2 | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-metal` | 0.2.2 | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-quartz-core` | 0.2.2 | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-symbols` | 0.2.2 | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-ui-kit` | 0.2.2 | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-uniform-type-identifiers` | 0.2.2 | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-user-notifications` | 0.2.2 | `MIT` | https://github.com/madsmtm/objc2 |
| `orbclient` | 0.3.55 | `MIT` | https://gitlab.redox-os.org/redox-os/orbclient |
| `phf` | 0.14.0 | `MIT` | https://github.com/rust-phf/rust-phf |
| `phf_generator` | 0.14.0 | `MIT` | https://github.com/rust-phf/rust-phf |
| `phf_macros` | 0.14.0 | `MIT` | https://github.com/rust-phf/rust-phf |
| `phf_shared` | 0.14.0 | `MIT` | https://github.com/rust-phf/rust-phf |
| `pico-args` | 0.5.0 | `MIT` | https://github.com/RazrFalcon/pico-args |
| `quick-xml` | 0.41.0 | `MIT` | https://github.com/tafia/quick-xml |
| `redox_syscall` | 0.4.1 | `MIT` | https://gitlab.redox-os.org/redox-os/syscall |
| `redox_syscall` | 0.5.18 | `MIT` | https://gitlab.redox-os.org/redox-os/syscall |
| `redox_syscall` | 0.9.5 | `MIT` | https://gitlab.redox-os.org/redox-os/kernel |
| `redox_users` | 0.5.3 | `MIT` | https://gitlab.redox-os.org/redox-os/users |
| `rgb` | 0.8.53 | `MIT` | https://github.com/kornelski/rust-rgb |
| `simd-adler32` | 0.3.10 | `MIT` | https://github.com/mcountryman/simd-adler32 |
| `slab` | 0.4.12 | `MIT` | https://github.com/tokio-rs/slab |
| `smithay-client-toolkit` | 0.19.2 | `MIT` | https://github.com/smithay/client-toolkit |
| `strict-num` | 0.1.1 | `MIT` | https://github.com/RazrFalcon/strict-num |
| `tokio` | 1.54.1 | `MIT` | https://github.com/tokio-rs/tokio |
| `tokio-macros` | 2.7.2 | `MIT` | https://github.com/tokio-rs/tokio |
| `tracing` | 0.1.44 | `MIT` | https://github.com/tokio-rs/tracing |
| `tracing-attributes` | 0.1.31 | `MIT` | https://github.com/tokio-rs/tracing |
| `tracing-core` | 0.1.36 | `MIT` | https://github.com/tokio-rs/tracing |
| `uds_windows` | 1.2.1 | `MIT` | https://github.com/haraldh/rust_uds_windows |
| `wayland-backend` | 0.3.17 | `MIT` | https://github.com/smithay/wayland-rs |
| `wayland-client` | 0.31.15 | `MIT` | https://github.com/smithay/wayland-rs |
| `wayland-csd-frame` | 0.3.0 | `MIT` | https://github.com/rust-windowing/wayland-csd-frame |
| `wayland-cursor` | 0.31.14 | `MIT` | https://github.com/smithay/wayland-rs |
| `wayland-protocols` | 0.32.13 | `MIT` | https://github.com/smithay/wayland-rs |
| `wayland-protocols-plasma` | 0.3.12 | `MIT` | https://github.com/smithay/wayland-rs |
| `wayland-protocols-wlr` | 0.3.12 | `MIT` | https://github.com/smithay/wayland-rs |
| `wayland-scanner` | 0.31.11 | `MIT` | https://github.com/smithay/wayland-rs |
| `wayland-sys` | 0.31.11 | `MIT` | https://github.com/smithay/wayland-rs |
| `winnow` | 1.0.5 | `MIT` | https://github.com/winnow-rs/winnow |
| `x11-dl` | 2.21.0 | `MIT` | https://github.com/AltF02/x11-rs.git |
| `xcursor` | 0.3.11 | `MIT` | https://github.com/esposm03/xcursor-rs |
| `xkbcommon-dl` | 0.4.2 | `MIT` | https://github.com/rust-windowing/xkbcommon-dl |
| `xml-rs` | 0.8.29 | `MIT` | https://github.com/kornelski/xml-rs |
| `zbus` | 5.19.0 | `MIT` | https://github.com/z-galaxy/zbus/ |
| `zbus-lockstep` | 0.5.2 | `MIT` | https://github.com/luukvanderduim/zbus-lockstep |
| `zbus-lockstep-macros` | 0.5.2 | `MIT` | https://github.com/luukvanderduim/zbus-lockstep |
| `zbus_macros` | 5.19.0 | `MIT` | https://github.com/z-galaxy/zbus/ |
| `zbus_names` | 4.3.5 | `MIT` | https://github.com/z-galaxy/zbus/ |
| `zbus_xml` | 5.2.1 | `MIT` | https://github.com/z-galaxy/zbus/ |
| `zcheapstr` | 1.2.0 | `MIT` | https://github.com/z-galaxy/zcheapstr/ |
| `zmij` | 1.0.23 | `MIT` | https://github.com/dtolnay/zmij |
| `zvariant` | 5.15.1 | `MIT` | https://github.com/z-galaxy/zbus/ |
| `zvariant_derive` | 5.15.1 | `MIT` | https://github.com/z-galaxy/zbus/ |
| `zvariant_utils` | 4.2.0 | `MIT` | https://github.com/z-galaxy/zbus/ |

</details>

### `Apache-2.0 OR MIT` (47 crates)

<details>
<summary>Show 47 crates</summary>

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `async-channel` | 2.5.0 | `Apache-2.0 OR MIT` | https://github.com/smol-rs/async-channel |
| `async-executor` | 1.14.1 | `Apache-2.0 OR MIT` | https://github.com/smol-rs/async-executor |
| `async-io` | 2.6.0 | `Apache-2.0 OR MIT` | https://github.com/smol-rs/async-io |
| `async-lock` | 3.5.0 | `Apache-2.0 OR MIT` | https://github.com/smol-rs/async-lock |
| `async-process` | 2.5.0 | `Apache-2.0 OR MIT` | https://github.com/smol-rs/async-process |
| `async-signal` | 0.2.14 | `Apache-2.0 OR MIT` | https://github.com/smol-rs/async-signal |
| `async-task` | 4.7.1 | `Apache-2.0 OR MIT` | https://github.com/smol-rs/async-task |
| `atomic-waker` | 1.1.2 | `Apache-2.0 OR MIT` | https://github.com/smol-rs/atomic-waker |
| `atspi` | 0.29.0 | `Apache-2.0 OR MIT` | https://github.com/odilia-app/atspi |
| `atspi-common` | 0.13.0 | `Apache-2.0 OR MIT` | https://github.com/odilia-app/atspi |
| `atspi-proxies` | 0.13.0 | `Apache-2.0 OR MIT` | https://github.com/odilia-app/atspi |
| `autocfg` | 1.5.1 | `Apache-2.0 OR MIT` | https://github.com/cuviper/autocfg |
| `bit-set` | 0.10.0 | `Apache-2.0 OR MIT` | https://github.com/contain-rs/bit-set |
| `bit-vec` | 0.9.1 | `Apache-2.0 OR MIT` | https://github.com/contain-rs/bit-vec |
| `blocking` | 1.7.0 | `Apache-2.0 OR MIT` | https://github.com/smol-rs/blocking |
| `color` | 0.3.3 | `Apache-2.0 OR MIT` | https://github.com/linebender/color |
| `concurrent-queue` | 2.5.0 | `Apache-2.0 OR MIT` | https://github.com/smol-rs/concurrent-queue |
| `equivalent` | 1.0.3 | `Apache-2.0 OR MIT` | https://github.com/indexmap-rs/equivalent |
| `event-listener` | 5.4.2 | `Apache-2.0 OR MIT` | https://github.com/smol-rs/event-listener |
| `event-listener-strategy` | 0.5.4 | `Apache-2.0 OR MIT` | https://github.com/smol-rs/event-listener-strategy |
| `fastrand` | 2.5.0 | `Apache-2.0 OR MIT` | https://github.com/smol-rs/fastrand |
| `fearless_simd` | 0.4.1 | `Apache-2.0 OR MIT` | https://github.com/linebender/fearless_simd |
| `futures-lite` | 2.6.1 | `Apache-2.0 OR MIT` | https://github.com/smol-rs/futures-lite |
| `glifo` | 0.3.0 | `Apache-2.0 OR MIT` | https://github.com/linebender/vello |
| `global-hotkey` | 0.10.0 | `Apache-2.0 OR MIT` | https://github.com/tauri-apps/global-hotkey |
| `indexmap` | 2.14.2 | `Apache-2.0 OR MIT` | https://github.com/indexmap-rs/indexmap |
| `kurbo` | 0.13.1 | `Apache-2.0 OR MIT` | https://github.com/linebender/kurbo |
| `linebender_resource_handle` | 0.1.1 | `Apache-2.0 OR MIT` | https://github.com/linebender/raw_resource_handle |
| `multiversion_no_op` | 1.0.0 | `Apache-2.0 OR MIT` | https://github.com/hsivonen/multiversion_no_op |
| `nohash-hasher` | 0.2.0 | `Apache-2.0 OR MIT` | https://github.com/paritytech/nohash-hasher |
| `parking` | 2.2.1 | `Apache-2.0 OR MIT` | https://github.com/smol-rs/parking |
| `peniko` | 0.6.1 | `Apache-2.0 OR MIT` | https://github.com/linebender/peniko |
| `pin-project` | 1.1.13 | `Apache-2.0 OR MIT` | https://github.com/taiki-e/pin-project |
| `pin-project-internal` | 1.1.13 | `Apache-2.0 OR MIT` | https://github.com/taiki-e/pin-project |
| `pin-project-lite` | 0.2.17 | `Apache-2.0 OR MIT` | https://github.com/taiki-e/pin-project-lite |
| `polling` | 3.11.0 | `Apache-2.0 OR MIT` | https://github.com/smol-rs/polling |
| `portable-atomic` | 1.15.0 | `Apache-2.0 OR MIT` | https://github.com/taiki-e/portable-atomic |
| `portable-atomic-util` | 0.2.8 | `Apache-2.0 OR MIT` | https://github.com/taiki-e/portable-atomic-util |
| `resvg` | 0.50.0 | `Apache-2.0 OR MIT` | https://github.com/linebender/resvg |
| `rustc-hash` | 2.1.3 | `Apache-2.0 OR MIT` | https://github.com/rust-lang/rustc-hash |
| `simd_cesu8` | 1.2.0 | `Apache-2.0 OR MIT` | https://github.com/seancroach/simd_cesu8 |
| `simplecss` | 0.2.2 | `Apache-2.0 OR MIT` | https://github.com/linebender/simplecss |
| `svgtypes` | 0.16.2 | `Apache-2.0 OR MIT` | https://github.com/linebender/svgtypes |
| `usvg` | 0.50.0 | `Apache-2.0 OR MIT` | https://github.com/linebender/resvg |
| `uuid` | 1.29.2 | `Apache-2.0 OR MIT` | https://github.com/uuid-rs/uuid |
| `vello_common` | 0.2.0 | `Apache-2.0 OR MIT` | https://github.com/linebender/vello |
| `vello_cpu` | 0.2.0 | `Apache-2.0 OR MIT` | https://github.com/linebender/vello |

</details>

### `MIT/Apache-2.0` (13 crates)

<details>
<summary>Show 13 crates</summary>

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `bitflags` | 1.3.2 | `MIT/Apache-2.0` | https://github.com/bitflags/bitflags |
| `core_detect` | 1.0.0 | `MIT/Apache-2.0` | https://github.com/thomcc/core_detect |
| `coreaudio-rs` | 0.14.2 | `MIT/Apache-2.0` | https://github.com/RustAudio/coreaudio-rs.git |
| `downcast-rs` | 1.2.1 | `MIT/Apache-2.0` | https://github.com/marcianx/downcast-rs |
| `foreign-types` | 0.5.0 | `MIT/Apache-2.0` | https://github.com/sfackler/foreign-types |
| `foreign-types-macros` | 0.2.4 | `MIT/Apache-2.0` | https://github.com/sfackler/foreign-types |
| `foreign-types-shared` | 0.3.1 | `MIT/Apache-2.0` | https://github.com/sfackler/foreign-types |
| `guillotiere` | 0.7.0 | `MIT/Apache-2.0` | https://github.com/nical/guillotiere |
| `plain` | 0.2.3 | `MIT/Apache-2.0` | https://github.com/randomites/plain |
| `scoped-tls` | 1.0.1 | `MIT/Apache-2.0` | https://github.com/alexcrichton/scoped-tls |
| `send_wrapper` | 0.6.0 | `MIT/Apache-2.0` | https://github.com/thk1/send_wrapper |
| `type-map` | 0.5.1 | `MIT/Apache-2.0` | https://github.com/kardeiz/type-map |
| `version_check` | 0.9.5 | `MIT/Apache-2.0` | https://github.com/SergioBenitez/version_check |

</details>

### `Apache-2.0` (12 crates)

<details>
<summary>Show 12 crates</summary>

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `accesskit_winit` | 0.34.2 | `Apache-2.0` | https://github.com/AccessKit/accesskit |
| `codespan-reporting` | 0.13.1 | `Apache-2.0` | https://github.com/brendanzab/codespan |
| `cpal` | 0.18.2 | `Apache-2.0` | https://github.com/RustAudio/cpal |
| `gethostname` | 1.1.0 | `Apache-2.0` | https://codeberg.org/swsnr/gethostname.rs.git |
| `gl_generator` | 0.14.0 | `Apache-2.0` | https://github.com/brendanzab/gl-rs/ |
| `glutin` | 0.32.3 | `Apache-2.0` | https://github.com/rust-windowing/glutin |
| `glutin_egl_sys` | 0.7.1 | `Apache-2.0` | https://github.com/rust-windowing/glutin |
| `glutin_glx_sys` | 0.6.1 | `Apache-2.0` | https://github.com/rust-windowing/glutin |
| `glutin_wgl_sys` | 0.6.1 | `Apache-2.0` | https://github.com/rust-windowing/glutin |
| `khronos_api` | 3.1.0 | `Apache-2.0` | https://github.com/brendanzab/gl-rs/ |
| `unicode-general-category` | 1.1.0 | `Apache-2.0` | https://github.com/yeslogic/unicode-general-category |
| `winit` | 0.30.13 | `Apache-2.0` | https://github.com/rust-windowing/winit |

</details>

### `Zlib OR Apache-2.0 OR MIT` (10 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `bytemuck` | 1.25.2 | `Zlib OR Apache-2.0 OR MIT` | https://github.com/Lokathor/bytemuck |
| `bytemuck_derive` | 1.12.1 | `Zlib OR Apache-2.0 OR MIT` | https://github.com/Lokathor/bytemuck |
| `dispatch2` | 0.3.1 | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-app-kit` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-audio-toolbox` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-avf-audio` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-core-audio` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-core-audio-types` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-core-foundation` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-ui-kit` | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |

### `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` (7 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `linux-raw-sys` | 0.12.1 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | https://github.com/sunfishcode/linux-raw-sys |
| `linux-raw-sys` | 0.4.15 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | https://github.com/sunfishcode/linux-raw-sys |
| `rustix` | 0.38.44 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | https://github.com/bytecodealliance/rustix |
| `rustix` | 1.1.6 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | https://github.com/bytecodealliance/rustix |
| `wasi` | 0.11.1+wasi-snapshot-preview1 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | https://github.com/bytecodealliance/wasi |
| `wasip2` | 1.0.4+wasi-0.2.12 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | https://github.com/bytecodealliance/wasi-rs |
| `wit-bindgen` | 0.57.1 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | https://github.com/bytecodealliance/wit-bindgen |

### `MIT OR Apache-2.0 OR Zlib` (6 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `cursor-icon` | 1.2.0 | `MIT OR Apache-2.0 OR Zlib` | https://github.com/rust-windowing/cursor-icon |
| `glow` | 0.17.0 | `MIT OR Apache-2.0 OR Zlib` | https://github.com/grovesNL/glow |
| `raw-window-handle` | 0.6.2 | `MIT OR Apache-2.0 OR Zlib` | https://github.com/rust-windowing/raw-window-handle |
| `xkeysym` | 0.2.1 | `MIT OR Apache-2.0 OR Zlib` | https://github.com/notgull/xkeysym |
| `zune-core` | 0.5.3 | `MIT OR Apache-2.0 OR Zlib` | https://github.com/etemesi254/zune-image |
| `zune-jpeg` | 0.5.15 | `MIT OR Apache-2.0 OR Zlib` | https://github.com/etemesi254/zune-image/tree/dev/crates/zune-jpeg |

### `MPL-2.0` (6 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `option-ext` | 0.2.0 | `MPL-2.0` | https://github.com/soc/option-ext.git |
| `symphonia` | 0.5.5 | `MPL-2.0` | https://github.com/pdeljanov/Symphonia |
| `symphonia-codec-pcm` | 0.5.5 | `MPL-2.0` | https://github.com/pdeljanov/Symphonia |
| `symphonia-core` | 0.5.5 | `MPL-2.0` | https://github.com/pdeljanov/Symphonia |
| `symphonia-format-riff` | 0.5.5 | `MPL-2.0` | https://github.com/pdeljanov/Symphonia |
| `symphonia-metadata` | 0.5.5 | `MPL-2.0` | https://github.com/pdeljanov/Symphonia |

### `Unlicense OR MIT` (3 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `byteorder-lite` | 0.1.0 | `Unlicense OR MIT` | https://github.com/image-rs/byteorder-lite |
| `memchr` | 2.8.3 | `Unlicense OR MIT` | https://github.com/BurntSushi/memchr |
| `winapi-util` | 0.1.11 | `Unlicense OR MIT` | https://github.com/BurntSushi/winapi-util |

### `Zlib` (3 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `foldhash` | 0.2.0 | `Zlib` | https://github.com/orlp/foldhash |
| `slotmap` | 1.1.1 | `Zlib` | https://github.com/orlp/slotmap |
| `zlib-rs` | 0.6.8 | `Zlib` | https://github.com/trifectatechfoundation/zlib-rs |

### `(MIT OR Apache-2.0) AND Unicode-3.0` (2 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `unicode-ident` | 1.0.27 | `(MIT OR Apache-2.0) AND Unicode-3.0` | https://github.com/dtolnay/unicode-ident |
| `unicode-properties` | 0.1.5 | `(MIT OR Apache-2.0) AND Unicode-3.0` | https://github.com/unicode-rs/unicode-properties |

### `Apache-2.0/MIT` (2 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `alsa` | 0.11.0 | `Apache-2.0/MIT` | https://github.com/diwic/alsa-rs |
| `rustc-hash` | 1.1.0 | `Apache-2.0/MIT` | https://github.com/rust-lang-nursery/rustc-hash |

### `BSD-2-Clause OR Apache-2.0 OR MIT` (2 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `zerocopy` | 0.8.63 | `BSD-2-Clause OR Apache-2.0 OR MIT` | https://github.com/google/zerocopy |
| `zerocopy-derive` | 0.8.63 | `BSD-2-Clause OR Apache-2.0 OR MIT` | https://github.com/google/zerocopy |

### `BSD-3-Clause` (2 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `tiny-skia` | 0.12.0 | `BSD-3-Clause` | https://github.com/linebender/tiny-skia |
| `tiny-skia-path` | 0.12.0 | `BSD-3-Clause` | https://github.com/linebender/tiny-skia/tree/master/path |

### `BSD-3-Clause OR Apache-2.0` (2 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `moxcms` | 0.8.1 | `BSD-3-Clause OR Apache-2.0` | https://github.com/awxkee/moxcms.git |
| `pxfm` | 0.1.30 | `BSD-3-Clause OR Apache-2.0` | https://github.com/awxkee/pxfm |

### `BSD-3-Clause OR MIT OR Apache-2.0` (2 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `num_enum` | 0.7.6 | `BSD-3-Clause OR MIT OR Apache-2.0` | https://github.com/illicitonion/num_enum |
| `num_enum_derive` | 0.7.6 | `BSD-3-Clause OR MIT OR Apache-2.0` | https://github.com/illicitonion/num_enum |

### `MIT OR Apache-2.0 OR LGPL-2.1-or-later` (2 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `r-efi` | 5.3.0 | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | https://github.com/r-efi/r-efi |
| `r-efi` | 6.0.0 | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | https://github.com/r-efi/r-efi |

### `MIT OR Zlib OR Apache-2.0` (2 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `miniz_oxide` | 0.8.9 | `MIT OR Zlib OR Apache-2.0` | https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide |
| `miniz_oxide` | 0.9.1 | `MIT OR Zlib OR Apache-2.0` | https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide |

### `Unlicense/MIT` (2 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `same-file` | 1.0.6 | `Unlicense/MIT` | https://github.com/BurntSushi/same-file |
| `walkdir` | 2.5.0 | `Unlicense/MIT` | https://github.com/BurntSushi/walkdir |

### `(Apache-2.0 OR MIT) AND BSD-3-Clause` (1 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `encoding_rs` | 0.8.44 | `(Apache-2.0 OR MIT) AND BSD-3-Clause` | https://github.com/hsivonen/encoding_rs |

### `(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0` (1 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `epaint_default_fonts` | 0.37.0 | `(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0` | https://github.com/emilk/egui/tree/main/crates/epaint_default_fonts |

### `0BSD OR MIT OR Apache-2.0` (1 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `adler2` | 2.0.1 | `0BSD OR MIT OR Apache-2.0` | https://github.com/oyvindln/adler2 |

### `Apache-2.0 AND MIT` (1 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `dpi` | 0.1.2 | `Apache-2.0 AND MIT` | https://github.com/rust-windowing/winit |

### `Apache-2.0 OR GPL-2.0-only` (1 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `self_cell` | 1.3.0 | `Apache-2.0 OR GPL-2.0-only` | https://github.com/Voultapher/self_cell |

### `BSD-2-Clause` (1 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `arrayref` | 0.3.9 | `BSD-2-Clause` | https://github.com/droundy/arrayref |

### `BSD-2-Clause OR MIT OR Apache-2.0` (1 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `mach2` | 0.6.0 | `BSD-2-Clause OR MIT OR Apache-2.0` | https://github.com/JohnTitor/mach2 |

### `ISC` (1 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `libloading` | 0.8.9 | `ISC` | https://github.com/nagisa/rust_libloading/ |

### `MIT / Apache-2.0` (1 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `cgl` | 0.3.2 | `MIT / Apache-2.0` | https://github.com/servo/cgl-rs |

### `Unlicense` (1 crates)

| Crate | Version | Licence field | Repository |
|---|---|---|---|
| `ksni` | 0.3.7 | `Unlicense` | https://github.com/iovxw/ksni |

## Regenerating this list

The dependency data is a snapshot of `Cargo.lock` at the time above. To regenerate it from the current lockfile, run the following. `--locked` makes Cargo fail rather than update the lockfile; `CARGO_TARGET_DIR` keeps build artefacts out of the repository. The command downloads metadata only and does not build the app.

```bash
export CARGO_TARGET_DIR=$HOME/.cache/tamatisi-target-notices
cargo metadata --format-version 1 --locked > /tmp/tamatisi-cargo-metadata.json
python3 -I - <<'PY'
import json
from collections import defaultdict

with open("/tmp/tamatisi-cargo-metadata.json", encoding="utf-8") as f:
    meta = json.load(f)

root = {p["id"] for p in meta["packages"] if p["name"] == "tamatisi"}
deps = [p for p in meta["packages"] if p["id"] not in root]
groups = defaultdict(list)
for p in deps:
    groups[p.get("license") or "NO LICENCE FIELD"].append(p)

print(f"{len(meta['packages'])} packages, {len(deps)} dependencies")
no = groups.pop("NO LICENCE FIELD", [])
if no:
    print("\n## Crates with no licence field\n")
    for p in sorted(no, key=lambda p: p["name"]):
        print(f"- `{p['name']}` {p['version']} — {p.get('repository') or 'repository not stated'}")

for lic in sorted(groups, key=lambda l: (-len(groups[l]), l)):
    rows = sorted(groups[lic], key=lambda p: (p["name"].lower(), p["version"]))
    print(f"\n### `{lic}` ({len(rows)} crates)\n")
    print("| Crate | Version | Licence field | Repository |")
    print("|---|---|---|---|")
    for p in rows:
        repo = p.get("repository") or "not stated in cargo metadata"
        print(f"| `{p['name']}` | {p['version']} | `{p.get('license') or 'NONE'}` | {repo} |")
PY
```

The published groups above wrap the long ones in collapsed details blocks for length; the script prints the same tables without that wrapper.
