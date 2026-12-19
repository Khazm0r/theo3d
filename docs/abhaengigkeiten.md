# Abhängigkeiten und Rechte

Stand 19. Dezember 2026. **Theo** bezeichnet das Projekt und `theo` den lokalen Befehl. Die öffentliche Cargo-Suche ergab für [theo 0.1.0](https://crates.io/crates/theo/0.1.0) ein unabhängiges Grafikpaket. Deshalb heißt das Hauptpaket hier `theo3d`. Zum Prüfzeitpunkt erschien zu `cargo search theo3d` kein exakter Treffer. Weder eine Namensreservierung noch eine Markenprüfung oder Veröffentlichung hat stattgefunden.

Für den eigenen Code und die Dokumentation von Theo3D gilt die [MIT-Lizenz](../LICENSE). In allen lokalen Manifesten steht `publish = false`. Dieser Schalter verhindert ein gewöhnliches `cargo publish` und ersetzt keine Lizenz. Die Rechte der Bibliotheken verbleiben bei den jeweiligen Urhebern. Die [Analyse von Bob](bob.md) beschreibt den davon getrennten Lizenzbefund. Aus Bob wurden weder Quellen noch Modelle in Theo eingebunden.

## Cargo

Das Paket `theo-render` verwendet `png` für die eigenständige Bildausgabe und eingebettete Texturen. Gegenüber 0.3 kommen dadurch zehn externe Paketversionen hinzu. Die Mindestversion des Hauptprojekts bleibt Rust 1.85.0.

Die beiden Rust-Lockfiles enthalten in 1.0 47 externe Versionen im Hauptprojekt und 42 im isolierten Messprojekt. Insgesamt sind es 60 verschiedene Paare aus Name und Version. Die Tabelle erfasst auch Build-Abhängigkeiten und zielsystemspezifische Pakete. Die Spalte Rust gibt die in den Paketmetadaten genannte Mindestversion an, sofern vorhanden. Für `x86_64-pc-windows-msvc` stehen 43 externe Versionen in den gefilterten Metadaten des Hauptprojekts.

| Paket | Version | Bereich | Rust | Lizenzangabe |
| --- | --- | --- | --- | --- |
| [adler2](https://crates.io/crates/adler2/2.0.1) | 2.0.1 | Engine | – | `0BSD OR MIT OR Apache-2.0` |
| [aho-corasick](https://crates.io/crates/aho-corasick/1.1.5) | 1.1.5 | Messung | 1.60.0 | `Unlicense OR MIT` |
| [anstyle](https://crates.io/crates/anstyle/1.0.15) | 1.0.15 | Engine | 1.66.0 | `MIT OR Apache-2.0` |
| [anyhow](https://crates.io/crates/anyhow/1.0.105) | 1.0.105 | Messung | 1.68 | `MIT OR Apache-2.0` |
| [autocfg](https://crates.io/crates/autocfg/1.5.2) | 1.5.2 | beide | 1.0 | `Apache-2.0 OR MIT` |
| [base64](https://crates.io/crates/base64/0.22.1) | 0.22.1 | Messung | 1.48.0 | `MIT OR Apache-2.0` |
| [base64](https://crates.io/crates/base64/0.23.1) | 0.23.1 | Engine | 1.71.0 | `MIT OR Apache-2.0` |
| [bit-set](https://crates.io/crates/bit-set/0.8.0) | 0.8.0 | Messung | – | `Apache-2.0 OR MIT` |
| [bit-vec](https://crates.io/crates/bit-vec/0.8.0) | 0.8.0 | Messung | – | `Apache-2.0 OR MIT` |
| [bitflags](https://crates.io/crates/bitflags/2.13.2) | 2.13.2 | beide | 1.56.0 | `MIT OR Apache-2.0` |
| [bstr](https://crates.io/crates/bstr/1.14.0) | 1.14.0 | Messung | 1.65 | `MIT OR Apache-2.0` |
| [cfg-if](https://crates.io/crates/cfg-if/1.0.5) | 1.0.5 | Engine | 1.32 | `MIT OR Apache-2.0` |
| [clap](https://crates.io/crates/clap/4.6.10) | 4.6.10 | Engine | 1.85 | `MIT OR Apache-2.0` |
| [clap_builder](https://crates.io/crates/clap_builder/4.6.10) | 4.6.10 | Engine | 1.85 | `MIT OR Apache-2.0` |
| [clap_derive](https://crates.io/crates/clap_derive/4.6.9) | 4.6.9 | Engine | 1.85 | `MIT OR Apache-2.0` |
| [clap_lex](https://crates.io/crates/clap_lex/1.1.2) | 1.1.2 | Engine | 1.85 | `MIT OR Apache-2.0` |
| [crc32fast](https://crates.io/crates/crc32fast/1.5.6) | 1.5.6 | Engine | 1.63 | `MIT OR Apache-2.0` |
| [errno](https://crates.io/crates/errno/0.3.15) | 0.3.15 | beide | 1.56 | `MIT OR Apache-2.0` |
| [fancy-regex](https://crates.io/crates/fancy-regex/0.19.2) | 0.19.2 | Messung | 1.66 | `MIT` |
| [fastrand](https://crates.io/crates/fastrand/2.5.0) | 2.5.0 | beide | 1.63 | `Apache-2.0 OR MIT` |
| [fdeflate](https://crates.io/crates/fdeflate/0.3.7) | 0.3.7 | Engine | 1.67.0 | `MIT OR Apache-2.0` |
| [flate2](https://crates.io/crates/flate2/1.1.11) | 1.1.11 | Engine | 1.67.0 | `MIT OR Apache-2.0` |
| [glam](https://crates.io/crates/glam/0.34.3) | 0.34.3 | beide | 1.85.0 | `MIT OR Apache-2.0` |
| [heck](https://crates.io/crates/heck/0.5.0) | 0.5.0 | Engine | 1.56 | `MIT OR Apache-2.0` |
| [itoa](https://crates.io/crates/itoa/1.0.19) | 1.0.19 | beide | 1.68 | `MIT OR Apache-2.0` |
| [libc](https://crates.io/crates/libc/0.2.191) | 0.2.191 | beide | 1.65 | `MIT OR Apache-2.0` |
| [libm](https://crates.io/crates/libm/0.2.16) | 0.2.16 | beide | 1.63 | `MIT` |
| [linux-raw-sys](https://crates.io/crates/linux-raw-sys/0.12.1) | 0.12.1 | beide | 1.63 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` |
| [memchr](https://crates.io/crates/memchr/2.8.4) | 2.8.4 | beide | 1.61 | `Unlicense OR MIT` |
| [miniz_oxide](https://crates.io/crates/miniz_oxide/0.8.9) | 0.8.9 | Engine | – | `MIT OR Zlib OR Apache-2.0` |
| [miniz_oxide](https://crates.io/crates/miniz_oxide/0.9.1) | 0.9.1 | Engine | – | `MIT OR Zlib OR Apache-2.0` |
| [num-bigint](https://crates.io/crates/num-bigint/0.4.8) | 0.4.8 | beide | 1.60 | `MIT OR Apache-2.0` |
| [num-integer](https://crates.io/crates/num-integer/0.1.47) | 0.1.47 | beide | 1.31 | `MIT OR Apache-2.0` |
| [num-rational](https://crates.io/crates/num-rational/0.4.2) | 0.4.2 | beide | 1.60 | `MIT OR Apache-2.0` |
| [num-traits](https://crates.io/crates/num-traits/0.2.19) | 0.2.19 | beide | 1.60 | `MIT OR Apache-2.0` |
| [once_cell](https://crates.io/crates/once_cell/1.21.4) | 1.21.4 | beide | 1.65 | `MIT OR Apache-2.0` |
| [png](https://crates.io/crates/png/0.18.1) | 0.18.1 | Engine | 1.73 | `MIT OR Apache-2.0` |
| [proc-macro2](https://crates.io/crates/proc-macro2/1.0.107) | 1.0.107 | beide | 1.71 | `MIT OR Apache-2.0` |
| [quote](https://crates.io/crates/quote/1.0.47) | 1.0.47 | beide | 1.71 | `MIT OR Apache-2.0` |
| [regex](https://crates.io/crates/regex/1.13.2) | 1.13.2 | Messung | 1.65 | `MIT OR Apache-2.0` |
| [regex-automata](https://crates.io/crates/regex-automata/0.4.19) | 0.4.19 | Messung | 1.65 | `MIT OR Apache-2.0` |
| [regex-syntax](https://crates.io/crates/regex-syntax/0.8.12) | 0.8.12 | Messung | 1.65 | `MIT OR Apache-2.0` |
| [robust](https://crates.io/crates/robust/1.2.0) | 1.2.0 | beide | – | `MIT OR Apache-2.0` |
| [rustc-hash](https://crates.io/crates/rustc-hash/2.1.5) | 2.1.5 | Messung | 1.77 | `Apache-2.0 OR MIT` |
| [rustix](https://crates.io/crates/rustix/1.1.6) | 1.1.6 | beide | 1.65 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` |
| [serde](https://crates.io/crates/serde/1.0.230) | 1.0.230 | beide | 1.71 | `MIT OR Apache-2.0` |
| [serde_core](https://crates.io/crates/serde_core/1.0.230) | 1.0.230 | beide | 1.71 | `MIT OR Apache-2.0` |
| [serde_derive](https://crates.io/crates/serde_derive/1.0.230) | 1.0.230 | beide | 1.71 | `MIT OR Apache-2.0` |
| [serde_json](https://crates.io/crates/serde_json/1.0.157) | 1.0.157 | beide | 1.71 | `MIT OR Apache-2.0` |
| [serde_path_to_error](https://crates.io/crates/serde_path_to_error/0.1.20) | 0.1.20 | Engine | 1.61 | `MIT OR Apache-2.0` |
| [simd-adler32](https://crates.io/crates/simd-adler32/0.3.10) | 0.3.10 | Engine | – | `MIT` |
| [syn](https://crates.io/crates/syn/3.0.10) | 3.0.10 | beide | 1.71 | `MIT OR Apache-2.0` |
| [tempfile](https://crates.io/crates/tempfile/3.27.0) | 3.27.0 | beide | 1.63 | `MIT OR Apache-2.0` |
| [tiktoken-rs](https://crates.io/crates/tiktoken-rs/0.12.1) | 0.12.1 | Messung | 1.85.0 | `MIT` |
| [unicode-ident](https://crates.io/crates/unicode-ident/1.0.27) | 1.0.27 | beide | 1.71 | `(MIT OR Apache-2.0) AND Unicode-3.0` |
| [wait4](https://crates.io/crates/wait4/0.2.0) | 0.2.0 | Messung | 1.95 | `MIT` |
| [windows-link](https://crates.io/crates/windows-link/0.2.1) | 0.2.1 | beide | 1.71 | `MIT OR Apache-2.0` |
| [windows-sys](https://crates.io/crates/windows-sys/0.61.2) | 0.61.2 | beide | 1.71 | `MIT OR Apache-2.0` |
| [zlib-rs](https://crates.io/crates/zlib-rs/0.6.10) | 0.6.10 | Engine | 1.75 | `Zlib` |
| [zmij](https://crates.io/crates/zmij/1.0.23) | 1.0.23 | beide | 1.71 | `MIT` |

Erneut ermitteln mit

```sh
cargo metadata --locked --format-version 1
cargo metadata --locked --format-version 1 --manifest-path tools/measure/Cargo.toml
cargo tree --locked -e normal,build
```

Die direkten Bibliotheken der Engine bieten jeweils eine MIT-Option. Bei `unicode-ident` ist zusätzlich `Unicode-3.0` zu berücksichtigen. Die transitive Abhängigkeit `zlib-rs` führt `Zlib`. Vor einer öffentlichen Weitergabe sind die tatsächlich gewählten Lizenzvarianten, Hinweise und die Lizenzlage der jeweiligen Toolchain und Standardbibliothek zu prüfen. Ein SPDX-Feld allein ist kein vollständiger Lizenztext.

## Korrekturlauf ab 0.5

Die lokale Suche und der parallele Modellaufbau nutzen die bestehenden Rust-Abhängigkeiten und die Standardbibliothek. Die CLI braucht zur Laufzeit weder Python noch einen Dienst. Der optionale [MCP-Prozess](../tools/mcp/README.md) läuft mit Python ab 3.10 ohne zusätzliche Module und startet die ausgewählte Theo-Datei. Der Tokenizer bleibt im getrennten Messwerkzeug. Der Suchprozess selbst begrenzt das Änderungsprotokoll konservativ über seine UTF-8-Länge.

## Vom Spieleexport bis 1.0

Die Befehle `game`, `generate`, `world` und `info` verwenden den gleichen Rust-Abhängigkeitsbestand. Seit 0.8 verwendet das Hauptpaket `libm` direkt für reproduzierbare Funktionen in den Generatoren. Das Paket war bereits Teil des Lockfiles. Die Tabelle wurde gegen beide Cargo-Metadatenbestände der 1.0 geprüft.

## Externe Testsoftware

* [Ajv 8.18.0](https://www.npmjs.com/package/ajv/v/8.18.0) prüft in `tools/validate/schemas.cjs` die mitgelieferten Beispiele gegen die sechs JSON-Schemas. Das separate npm-Lockfile enthält auch die vier Hilfsbibliotheken von Ajv. Beim Starten von Theo werden diese Pakete nicht geladen.
* Godot 4 ist für die optionalen Importprüfungen in `tools/engine` vorgesehen. Theo schreibt Szenen, Daten und Skripte und enthält keine Kopie der Engine.

* [glTF-Validator 2.0.0-dev.3.10](https://www.npmjs.com/package/gltf-validator/v/2.0.0-dev.3.10) gibt Apache-2.0 an. Version und Integrität stehen in `tools/validate/package-lock.json`. Das Paket wird nur zur Prüfung installiert.
* [Blender](https://www.blender.org/about/license/) läuft über einen gesonderten Prozess. In der Cloud wurde Version 4.3.2 eingesetzt, unter Windows 5.3.0. Die lokalen Vergleichsprogramme wurden eigens für die Szenen erstellt. Es wird keine Blender-Installation mitgeliefert.
* Die Tokenisierung samt Vokabular bleibt im optionalen, getrennt gebauten Messprogramm. Weder diese Binärdatei noch Vokabulardateien sind Teil des Modellierers.

Die Auswahl und die Auswirkungen der Bibliotheken auf numerische Genauigkeit, Tokenkosten, Plattformen und Größe stehen in den [Architekturentscheidungen](architektur.md).
