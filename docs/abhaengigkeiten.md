# Abhängigkeiten und Rechte

Abhängigkeitsliste vom 21. Dezember 2026. Namenssuche vom 19. Dezember 2026. **Theo** bezeichnet das Projekt und `theo` den lokalen Befehl. Die öffentliche Cargo-Suche ergab für [theo 0.1.0](https://crates.io/crates/theo/0.1.0) ein unabhängiges Grafikpaket. Deshalb heißt das Hauptpaket hier `theo3d`. Zum Prüfzeitpunkt erschien zu `cargo search theo3d` kein exakter Treffer. Weder eine Namensreservierung noch eine Markenprüfung oder Veröffentlichung hat stattgefunden.

Für den eigenen Code und die Dokumentation von Theo3D gilt die [MIT-Lizenz](../LICENSE). In allen lokalen Manifesten steht `publish = false`. Dieser Schalter verhindert ein gewöhnliches `cargo publish` und ersetzt keine Lizenz. Die Rechte der Bibliotheken verbleiben bei den jeweiligen Urhebern. Die [Analyse von Bob](bob.md) beschreibt den davon getrennten Lizenzbefund. Aus Bob wurden weder Quellen noch Modelle in Theo eingebunden.

## Cargo

Das Paket `theo-render` verwendet `png` für die eigenständige Bildausgabe und eingebettete Texturen. Die Voreinstellung ab 1.2 aktiviert die optionalen Pakete `wgpu`, `bytemuck` und `pollster` für [Vulkan](gpu.md). `cargo build --locked --no-default-features` lässt diesen Pfad weg. Die Mindestversion des Hauptprojekts bleibt Rust 1.85.0.

Für den [Bildvergleich](concept.md) liest `theo-render` JPEG mit `zune-jpeg` und WebP mit `image-webp`. Beide sind reines Rust.

Für den optionalen [GLB-Transport](meshopt.md) verwendet `theo-io` [meshopt-rs 0.1.2](https://github.com/yzsolt/meshopt-rs) unter MIT. Das Cargo-Merkmal `experimental` schaltet den reihenfolgetreuen Index-Codec frei. `crc32fast` steht bereits im Lockfile und ist jetzt eine direkte Abhängigkeit für die Wiederherstellungsprüfung.

Die beiden Rust-Lockfiles enthalten nach 1.3.6 134 externe Versionen im Hauptprojekt und 42 im isolierten Messprojekt. Insgesamt sind es 145 verschiedene Paare aus Name und Version. Die Tabelle erfasst auch Build-Abhängigkeiten und zielsystemspezifische Pakete. Die Spalte Rust gibt die in den Paketmetadaten genannte Mindestversion an, sofern vorhanden. Für `x86_64-pc-windows-msvc` stehen 105 externe Versionen in den gefilterten Metadaten des Hauptprojekts.

| Paket | Version | Bereich | Rust | Lizenzangabe |
| --- | --- | --- | --- | --- |
| [adler2](https://crates.io/crates/adler2/2.0.1) | 2.0.1 | Engine | – | `0BSD OR MIT OR Apache-2.0` |
| [aho-corasick](https://crates.io/crates/aho-corasick/1.1.5) | 1.1.5 | Messung | 1.60.0 | `Unlicense OR MIT` |
| [android_system_properties](https://crates.io/crates/android_system_properties/0.1.7) | 0.1.7 | Engine | – | `MIT OR Apache-2.0` |
| [anstyle](https://crates.io/crates/anstyle/1.0.15) | 1.0.15 | Engine | 1.66.0 | `MIT OR Apache-2.0` |
| [anyhow](https://crates.io/crates/anyhow/1.0.105) | 1.0.105 | Messung | 1.68 | `MIT OR Apache-2.0` |
| [arrayvec](https://crates.io/crates/arrayvec/0.7.9) | 0.7.9 | Engine | 1.51 | `MIT OR Apache-2.0` |
| [ash](https://crates.io/crates/ash/0.38.0+1.3.281) | 0.38.0+1.3.281 | Engine | 1.69.0 | `MIT OR Apache-2.0` |
| [autocfg](https://crates.io/crates/autocfg/1.5.2) | 1.5.2 | beide | 1.0 | `Apache-2.0 OR MIT` |
| [base64](https://crates.io/crates/base64/0.22.1) | 0.22.1 | Messung | 1.48.0 | `MIT OR Apache-2.0` |
| [base64](https://crates.io/crates/base64/0.23.1) | 0.23.1 | Engine | 1.71.0 | `MIT OR Apache-2.0` |
| [bit-set](https://crates.io/crates/bit-set/0.8.0) | 0.8.0 | beide | – | `Apache-2.0 OR MIT` |
| [bit-vec](https://crates.io/crates/bit-vec/0.8.0) | 0.8.0 | beide | – | `Apache-2.0 OR MIT` |
| [bitflags](https://crates.io/crates/bitflags/2.13.2) | 2.13.2 | beide | 1.56.0 | `MIT OR Apache-2.0` |
| [bstr](https://crates.io/crates/bstr/1.14.0) | 1.14.0 | Messung | 1.65 | `MIT OR Apache-2.0` |
| [bumpalo](https://crates.io/crates/bumpalo/3.20.4) | 3.20.4 | Engine | 1.71.1 | `MIT OR Apache-2.0` |
| [bytemuck](https://crates.io/crates/bytemuck/1.25.2) | 1.25.2 | Engine | – | `Zlib OR Apache-2.0 OR MIT` |
| [bytemuck_derive](https://crates.io/crates/bytemuck_derive/1.12.1) | 1.12.1 | Engine | 1.71 | `Zlib OR Apache-2.0 OR MIT` |
| [byteorder-lite](https://crates.io/crates/byteorder-lite/0.1.0) | 0.1.0 | Engine | 1.60 | `Unlicense OR MIT` |
| [cfg-if](https://crates.io/crates/cfg-if/1.0.5) | 1.0.5 | Engine | 1.32 | `MIT OR Apache-2.0` |
| [cfg_aliases](https://crates.io/crates/cfg_aliases/0.2.2) | 0.2.2 | Engine | – | `MIT` |
| [clap](https://crates.io/crates/clap/4.6.10) | 4.6.10 | Engine | 1.85 | `MIT OR Apache-2.0` |
| [clap_builder](https://crates.io/crates/clap_builder/4.6.10) | 4.6.10 | Engine | 1.85 | `MIT OR Apache-2.0` |
| [clap_derive](https://crates.io/crates/clap_derive/4.6.9) | 4.6.9 | Engine | 1.85 | `MIT OR Apache-2.0` |
| [clap_lex](https://crates.io/crates/clap_lex/1.1.2) | 1.1.2 | Engine | 1.85 | `MIT OR Apache-2.0` |
| [codespan-reporting](https://crates.io/crates/codespan-reporting/0.12.0) | 0.12.0 | Engine | 1.67 | `Apache-2.0` |
| [crc32fast](https://crates.io/crates/crc32fast/1.5.6) | 1.5.6 | Engine | 1.63 | `MIT OR Apache-2.0` |
| [crunchy](https://crates.io/crates/crunchy/0.2.4) | 0.2.4 | Engine | – | `MIT` |
| [document-features](https://crates.io/crates/document-features/0.2.12) | 0.2.12 | Engine | 1.56 | `MIT OR Apache-2.0` |
| [equivalent](https://crates.io/crates/equivalent/1.0.3) | 1.0.3 | Engine | 1.6 | `Apache-2.0 OR MIT` |
| [errno](https://crates.io/crates/errno/0.3.15) | 0.3.15 | beide | 1.56 | `MIT OR Apache-2.0` |
| [fancy-regex](https://crates.io/crates/fancy-regex/0.19.2) | 0.19.2 | Messung | 1.66 | `MIT` |
| [fastrand](https://crates.io/crates/fastrand/2.5.0) | 2.5.0 | beide | 1.63 | `Apache-2.0 OR MIT` |
| [fdeflate](https://crates.io/crates/fdeflate/0.3.7) | 0.3.7 | Engine | 1.67.0 | `MIT OR Apache-2.0` |
| [flate2](https://crates.io/crates/flate2/1.1.11) | 1.1.11 | Engine | 1.67.0 | `MIT OR Apache-2.0` |
| [foldhash](https://crates.io/crates/foldhash/0.1.5) | 0.1.5 | Engine | 1.60 | `Zlib` |
| [futures-core](https://crates.io/crates/futures-core/0.3.34) | 0.3.34 | Engine | 1.36 | `MIT OR Apache-2.0` |
| [futures-task](https://crates.io/crates/futures-task/0.3.34) | 0.3.34 | Engine | 1.71 | `MIT OR Apache-2.0` |
| [futures-util](https://crates.io/crates/futures-util/0.3.34) | 0.3.34 | Engine | 1.71 | `MIT OR Apache-2.0` |
| [glam](https://crates.io/crates/glam/0.34.3) | 0.34.3 | beide | 1.85.0 | `MIT OR Apache-2.0` |
| [gpu-alloc](https://crates.io/crates/gpu-alloc/0.6.2) | 0.6.2 | Engine | – | `MIT OR Apache-2.0` |
| [gpu-alloc-types](https://crates.io/crates/gpu-alloc-types/0.3.1) | 0.3.1 | Engine | – | `MIT OR Apache-2.0` |
| [gpu-descriptor](https://crates.io/crates/gpu-descriptor/0.3.2) | 0.3.2 | Engine | – | `MIT OR Apache-2.0` |
| [gpu-descriptor-types](https://crates.io/crates/gpu-descriptor-types/0.2.0) | 0.2.0 | Engine | – | `MIT OR Apache-2.0` |
| [half](https://crates.io/crates/half/2.7.1) | 2.7.1 | Engine | 1.81 | `MIT OR Apache-2.0` |
| [hashbrown](https://crates.io/crates/hashbrown/0.15.5) | 0.15.5 | Engine | 1.65.0 | `MIT OR Apache-2.0` |
| [hashbrown](https://crates.io/crates/hashbrown/0.17.2) | 0.17.2 | Engine | 1.85.0 | `MIT OR Apache-2.0` |
| [heck](https://crates.io/crates/heck/0.5.0) | 0.5.0 | Engine | 1.56 | `MIT OR Apache-2.0` |
| [hexf-parse](https://crates.io/crates/hexf-parse/0.2.1) | 0.2.1 | Engine | – | `CC0-1.0` |
| [image-webp](https://crates.io/crates/image-webp/0.2.5) | 0.2.5 | Engine | 1.80.1 | `MIT OR Apache-2.0` |
| [indexmap](https://crates.io/crates/indexmap/2.15.0) | 2.15.0 | Engine | 1.85 | `Apache-2.0 OR MIT` |
| [itoa](https://crates.io/crates/itoa/1.0.19) | 1.0.19 | beide | 1.68 | `MIT OR Apache-2.0` |
| [js-sys](https://crates.io/crates/js-sys/0.3.107) | 0.3.107 | Engine | 1.81 | `MIT OR Apache-2.0` |
| [libc](https://crates.io/crates/libc/0.2.191) | 0.2.191 | beide | 1.65 | `MIT OR Apache-2.0` |
| [libloading](https://crates.io/crates/libloading/0.8.9) | 0.8.9 | Engine | 1.71.0 | `ISC` |
| [libm](https://crates.io/crates/libm/0.2.16) | 0.2.16 | beide | 1.63 | `MIT` |
| [linux-raw-sys](https://crates.io/crates/linux-raw-sys/0.12.1) | 0.12.1 | beide | 1.63 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` |
| [litrs](https://crates.io/crates/litrs/1.1.0) | 1.1.0 | Engine | 1.56 | `MIT OR Apache-2.0` |
| [lock_api](https://crates.io/crates/lock_api/0.4.14) | 0.4.14 | Engine | 1.71.0 | `MIT OR Apache-2.0` |
| [log](https://crates.io/crates/log/0.4.35) | 0.4.35 | Engine | 1.71.0 | `MIT OR Apache-2.0` |
| [memchr](https://crates.io/crates/memchr/2.8.4) | 2.8.4 | beide | 1.61 | `Unlicense OR MIT` |
| [meshopt-rs](https://crates.io/crates/meshopt-rs/0.1.2) | 0.1.2 | Engine | – | `MIT` |
| [miniz_oxide](https://crates.io/crates/miniz_oxide/0.8.9) | 0.8.9 | Engine | – | `MIT OR Zlib OR Apache-2.0` |
| [miniz_oxide](https://crates.io/crates/miniz_oxide/0.9.1) | 0.9.1 | Engine | – | `MIT OR Zlib OR Apache-2.0` |
| [naga](https://crates.io/crates/naga/26.0.0) | 26.0.0 | Engine | 1.82.0 | `MIT OR Apache-2.0` |
| [num-bigint](https://crates.io/crates/num-bigint/0.4.8) | 0.4.8 | beide | 1.60 | `MIT OR Apache-2.0` |
| [num-integer](https://crates.io/crates/num-integer/0.1.47) | 0.1.47 | beide | 1.31 | `MIT OR Apache-2.0` |
| [num-rational](https://crates.io/crates/num-rational/0.4.2) | 0.4.2 | beide | 1.60 | `MIT OR Apache-2.0` |
| [num-traits](https://crates.io/crates/num-traits/0.2.19) | 0.2.19 | beide | 1.60 | `MIT OR Apache-2.0` |
| [once_cell](https://crates.io/crates/once_cell/1.21.4) | 1.21.4 | beide | 1.65 | `MIT OR Apache-2.0` |
| [ordered-float](https://crates.io/crates/ordered-float/5.0.0) | 5.0.0 | Engine | 1.63 | `MIT` |
| [parking_lot](https://crates.io/crates/parking_lot/0.12.5) | 0.12.5 | Engine | 1.71 | `MIT OR Apache-2.0` |
| [parking_lot_core](https://crates.io/crates/parking_lot_core/0.9.12) | 0.9.12 | Engine | 1.71.0 | `MIT OR Apache-2.0` |
| [pin-project-lite](https://crates.io/crates/pin-project-lite/0.2.19) | 0.2.19 | Engine | 1.37 | `Apache-2.0 OR MIT` |
| [png](https://crates.io/crates/png/0.18.1) | 0.18.1 | Engine | 1.73 | `MIT OR Apache-2.0` |
| [pollster](https://crates.io/crates/pollster/0.4.0) | 0.4.0 | Engine | – | `Apache-2.0/MIT` |
| [portable-atomic](https://crates.io/crates/portable-atomic/1.15.0) | 1.15.0 | Engine | 1.34 | `Apache-2.0 OR MIT` |
| [portable-atomic-util](https://crates.io/crates/portable-atomic-util/0.2.8) | 0.2.8 | Engine | 1.36 | `Apache-2.0 OR MIT` |
| [proc-macro2](https://crates.io/crates/proc-macro2/1.0.107) | 1.0.107 | beide | 1.71 | `MIT OR Apache-2.0` |
| [profiling](https://crates.io/crates/profiling/1.0.18) | 1.0.18 | Engine | 1.60 | `MIT OR Apache-2.0` |
| [quick-error](https://crates.io/crates/quick-error/2.0.1) | 2.0.1 | Engine | – | `MIT/Apache-2.0` |
| [quote](https://crates.io/crates/quote/1.0.47) | 1.0.47 | beide | 1.71 | `MIT OR Apache-2.0` |
| [raw-window-handle](https://crates.io/crates/raw-window-handle/0.6.2) | 0.6.2 | Engine | 1.64 | `MIT OR Apache-2.0 OR Zlib` |
| [redox_syscall](https://crates.io/crates/redox_syscall/0.5.18) | 0.5.18 | Engine | – | `MIT` |
| [regex](https://crates.io/crates/regex/1.13.2) | 1.13.2 | Messung | 1.65 | `MIT OR Apache-2.0` |
| [regex-automata](https://crates.io/crates/regex-automata/0.4.19) | 0.4.19 | Messung | 1.65 | `MIT OR Apache-2.0` |
| [regex-syntax](https://crates.io/crates/regex-syntax/0.8.12) | 0.8.12 | Messung | 1.65 | `MIT OR Apache-2.0` |
| [renderdoc-sys](https://crates.io/crates/renderdoc-sys/1.1.0) | 1.1.0 | Engine | – | `MIT OR Apache-2.0` |
| [robust](https://crates.io/crates/robust/1.2.0) | 1.2.0 | beide | – | `MIT OR Apache-2.0` |
| [rustc-hash](https://crates.io/crates/rustc-hash/1.1.0) | 1.1.0 | Engine | – | `Apache-2.0/MIT` |
| [rustc-hash](https://crates.io/crates/rustc-hash/2.1.5) | 2.1.5 | Messung | 1.77 | `Apache-2.0 OR MIT` |
| [rustix](https://crates.io/crates/rustix/1.1.6) | 1.1.6 | beide | 1.65 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` |
| [rustversion](https://crates.io/crates/rustversion/1.0.23) | 1.0.23 | Engine | 1.31 | `MIT OR Apache-2.0` |
| [scopeguard](https://crates.io/crates/scopeguard/1.2.0) | 1.2.0 | Engine | – | `MIT OR Apache-2.0` |
| [serde](https://crates.io/crates/serde/1.0.230) | 1.0.230 | beide | 1.71 | `MIT OR Apache-2.0` |
| [serde_core](https://crates.io/crates/serde_core/1.0.230) | 1.0.230 | beide | 1.71 | `MIT OR Apache-2.0` |
| [serde_derive](https://crates.io/crates/serde_derive/1.0.230) | 1.0.230 | beide | 1.71 | `MIT OR Apache-2.0` |
| [serde_json](https://crates.io/crates/serde_json/1.0.157) | 1.0.157 | beide | 1.71 | `MIT OR Apache-2.0` |
| [serde_path_to_error](https://crates.io/crates/serde_path_to_error/0.1.20) | 0.1.20 | Engine | 1.61 | `MIT OR Apache-2.0` |
| [simd-adler32](https://crates.io/crates/simd-adler32/0.3.10) | 0.3.10 | Engine | – | `MIT` |
| [slab](https://crates.io/crates/slab/0.4.12) | 0.4.12 | Engine | 1.51 | `MIT` |
| [smallvec](https://crates.io/crates/smallvec/1.16.7) | 1.16.7 | Engine | – | `MIT OR Apache-2.0` |
| [spirv](https://crates.io/crates/spirv/0.3.0+sdk-1.3.268.0) | 0.3.0+sdk-1.3.268.0 | Engine | – | `Apache-2.0` |
| [static_assertions](https://crates.io/crates/static_assertions/1.1.0) | 1.1.0 | Engine | – | `MIT OR Apache-2.0` |
| [syn](https://crates.io/crates/syn/2.0.119) | 2.0.119 | Engine | 1.71 | `MIT OR Apache-2.0` |
| [syn](https://crates.io/crates/syn/3.0.10) | 3.0.10 | beide | 1.71 | `MIT OR Apache-2.0` |
| [tempfile](https://crates.io/crates/tempfile/3.27.0) | 3.27.0 | beide | 1.63 | `MIT OR Apache-2.0` |
| [thiserror](https://crates.io/crates/thiserror/2.0.21) | 2.0.21 | Engine | 1.77 | `MIT OR Apache-2.0` |
| [thiserror-impl](https://crates.io/crates/thiserror-impl/2.0.21) | 2.0.21 | Engine | 1.77 | `MIT OR Apache-2.0` |
| [tiktoken-rs](https://crates.io/crates/tiktoken-rs/0.12.1) | 0.12.1 | Messung | 1.85.0 | `MIT` |
| [unicode-ident](https://crates.io/crates/unicode-ident/1.0.27) | 1.0.27 | beide | 1.71 | `(MIT OR Apache-2.0) AND Unicode-3.0` |
| [unicode-width](https://crates.io/crates/unicode-width/0.2.3) | 0.2.3 | Engine | 1.66 | `MIT OR Apache-2.0` |
| [wait4](https://crates.io/crates/wait4/0.2.0) | 0.2.0 | Messung | 1.95 | `MIT` |
| [wasm-bindgen](https://crates.io/crates/wasm-bindgen/0.2.130) | 0.2.130 | Engine | 1.81 | `MIT OR Apache-2.0` |
| [wasm-bindgen-macro](https://crates.io/crates/wasm-bindgen-macro/0.2.130) | 0.2.130 | Engine | 1.81 | `MIT OR Apache-2.0` |
| [wasm-bindgen-macro-support](https://crates.io/crates/wasm-bindgen-macro-support/0.2.130) | 0.2.130 | Engine | 1.81 | `MIT OR Apache-2.0` |
| [wasm-bindgen-shared](https://crates.io/crates/wasm-bindgen-shared/0.2.130) | 0.2.130 | Engine | 1.81 | `MIT OR Apache-2.0` |
| [web-sys](https://crates.io/crates/web-sys/0.3.107) | 0.3.107 | Engine | 1.81 | `MIT OR Apache-2.0` |
| [wgpu](https://crates.io/crates/wgpu/26.0.1) | 26.0.1 | Engine | 1.84 | `MIT OR Apache-2.0` |
| [wgpu-core](https://crates.io/crates/wgpu-core/26.0.1) | 26.0.1 | Engine | 1.82.0 | `MIT OR Apache-2.0` |
| [wgpu-core-deps-windows-linux-android](https://crates.io/crates/wgpu-core-deps-windows-linux-android/26.0.0) | 26.0.0 | Engine | 1.76 | `MIT OR Apache-2.0` |
| [wgpu-hal](https://crates.io/crates/wgpu-hal/26.0.6) | 26.0.6 | Engine | 1.82.0 | `MIT OR Apache-2.0` |
| [wgpu-types](https://crates.io/crates/wgpu-types/26.0.0) | 26.0.0 | Engine | 1.82.0 | `MIT OR Apache-2.0` |
| [windows](https://crates.io/crates/windows/0.58.0) | 0.58.0 | Engine | 1.70 | `MIT OR Apache-2.0` |
| [windows-core](https://crates.io/crates/windows-core/0.58.0) | 0.58.0 | Engine | 1.70 | `MIT OR Apache-2.0` |
| [windows-implement](https://crates.io/crates/windows-implement/0.58.0) | 0.58.0 | Engine | 1.70 | `MIT OR Apache-2.0` |
| [windows-interface](https://crates.io/crates/windows-interface/0.58.0) | 0.58.0 | Engine | 1.70 | `MIT OR Apache-2.0` |
| [windows-link](https://crates.io/crates/windows-link/0.2.1) | 0.2.1 | beide | 1.71 | `MIT OR Apache-2.0` |
| [windows-result](https://crates.io/crates/windows-result/0.2.0) | 0.2.0 | Engine | 1.60 | `MIT OR Apache-2.0` |
| [windows-strings](https://crates.io/crates/windows-strings/0.1.0) | 0.1.0 | Engine | 1.60 | `MIT OR Apache-2.0` |
| [windows-sys](https://crates.io/crates/windows-sys/0.61.2) | 0.61.2 | beide | 1.71 | `MIT OR Apache-2.0` |
| [windows-targets](https://crates.io/crates/windows-targets/0.52.6) | 0.52.6 | Engine | 1.56 | `MIT OR Apache-2.0` |
| [windows_aarch64_gnullvm](https://crates.io/crates/windows_aarch64_gnullvm/0.52.6) | 0.52.6 | Engine | 1.56 | `MIT OR Apache-2.0` |
| [windows_aarch64_msvc](https://crates.io/crates/windows_aarch64_msvc/0.52.6) | 0.52.6 | Engine | 1.56 | `MIT OR Apache-2.0` |
| [windows_i686_gnu](https://crates.io/crates/windows_i686_gnu/0.52.6) | 0.52.6 | Engine | 1.56 | `MIT OR Apache-2.0` |
| [windows_i686_gnullvm](https://crates.io/crates/windows_i686_gnullvm/0.52.6) | 0.52.6 | Engine | 1.56 | `MIT OR Apache-2.0` |
| [windows_i686_msvc](https://crates.io/crates/windows_i686_msvc/0.52.6) | 0.52.6 | Engine | 1.56 | `MIT OR Apache-2.0` |
| [windows_x86_64_gnu](https://crates.io/crates/windows_x86_64_gnu/0.52.6) | 0.52.6 | Engine | 1.56 | `MIT OR Apache-2.0` |
| [windows_x86_64_gnullvm](https://crates.io/crates/windows_x86_64_gnullvm/0.52.6) | 0.52.6 | Engine | 1.56 | `MIT OR Apache-2.0` |
| [windows_x86_64_msvc](https://crates.io/crates/windows_x86_64_msvc/0.52.6) | 0.52.6 | Engine | 1.56 | `MIT OR Apache-2.0` |
| [zerocopy](https://crates.io/crates/zerocopy/0.8.66) | 0.8.66 | Engine | 1.56.0 | `BSD-2-Clause OR Apache-2.0 OR MIT` |
| [zerocopy-derive](https://crates.io/crates/zerocopy-derive/0.8.66) | 0.8.66 | Engine | – | `BSD-2-Clause OR Apache-2.0 OR MIT` |
| [zlib-rs](https://crates.io/crates/zlib-rs/0.6.10) | 0.6.10 | Engine | 1.75 | `Zlib` |
| [zmij](https://crates.io/crates/zmij/1.0.23) | 1.0.23 | beide | 1.71 | `MIT` |
| [zune-core](https://crates.io/crates/zune-core/0.5.5) | 0.5.5 | Engine | 1.75.0 | `MIT OR Apache-2.0 OR Zlib` |
| [zune-jpeg](https://crates.io/crates/zune-jpeg/0.5.17) | 0.5.17 | Engine | 1.77.1 | `MIT OR Apache-2.0 OR Zlib` |

Erneut ermitteln mit

```sh
cargo metadata --locked --format-version 1
cargo metadata --locked --format-version 1 --manifest-path tools/measure/Cargo.toml
cargo tree --locked -e normal,build
```

Die Lizenzangaben stammen aus den jeweiligen Paketmanifesten. Bei `unicode-ident` ist zusätzlich `Unicode-3.0` zu berücksichtigen. Die transitive Abhängigkeit `zlib-rs` führt `Zlib`. Vor einer öffentlichen Weitergabe sind die tatsächlich gewählten Lizenzvarianten, Hinweise und die Lizenzlage der jeweiligen Toolchain und Standardbibliothek zu prüfen. Ein SPDX-Feld allein ist kein vollständiger Lizenztext.

## Korrekturlauf ab 0.5

Die lokale Suche und der parallele Modellaufbau nutzen die bestehenden Rust-Abhängigkeiten und die Standardbibliothek. Die CLI braucht zur Laufzeit weder Python noch einen Dienst. Der optionale [MCP-Prozess](../tools/mcp/README.md) läuft mit Python ab 3.10 ohne zusätzliche Module und startet die ausgewählte Theo-Datei. Der Tokenizer bleibt im getrennten Messwerkzeug. Der Suchprozess selbst begrenzt das Änderungsprotokoll konservativ über seine UTF-8-Länge.

## Vom Spieleexport bis 1.0

Die Befehle `game`, `generate`, `world` und `info` verwenden den gleichen Rust-Abhängigkeitsbestand. Seit 0.8 verwendet das Hauptpaket `libm` direkt für reproduzierbare Funktionen in den Generatoren. Das Paket war bereits Teil des Lockfiles. Die Tabelle wurde gegen beide Cargo-Metadatenbestände der 1.2 geprüft.

## Externe Testsoftware

* [Ajv 8.18.0](https://www.npmjs.com/package/ajv/v/8.18.0) prüft in `tools/validate/schemas.cjs` die mitgelieferten Beispiele gegen die sechs JSON-Schemas. Das separate npm-Lockfile enthält auch die vier Hilfsbibliotheken von Ajv. Beim Starten von Theo werden diese Pakete nicht geladen.
* Godot 4 ist für die optionalen Importprüfungen in `tools/engine` vorgesehen. Theo schreibt Szenen, Daten und Skripte und enthält keine Kopie der Engine.

* [glTF-Validator 2.0.0-dev.3.10](https://www.npmjs.com/package/gltf-validator/v/2.0.0-dev.3.10) gibt Apache-2.0 an. Version und Integrität stehen in `tools/validate/package-lock.json`. Das Paket wird nur zur Prüfung installiert.
* [Blender](https://www.blender.org/about/license/) läuft über einen gesonderten Prozess. In der Cloud wurde Version 4.3.2 eingesetzt, unter Windows 5.3.0. Die lokalen Vergleichsprogramme wurden eigens für die Szenen erstellt. Es wird keine Blender-Installation mitgeliefert.
* Die Tokenisierung samt Vokabular bleibt im optionalen, getrennt gebauten Messprogramm. Weder diese Binärdatei noch Vokabulardateien sind Teil des Modellierers.

Die Auswahl und die Auswirkungen der Bibliotheken auf numerische Genauigkeit, Tokenkosten, Plattformen und Größe stehen in den [Architekturentscheidungen](architektur.md).
