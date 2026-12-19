# Kanten v0.1 · Zwischenbericht

> Historischer Entwicklungsbericht. Aktuelle Version und Lizenz stehen im [README](README.de.md) und in der [Lizenzdatei](LICENSE).

**Stand 19. Dezember 2026, 10:16 UTC** · Rust-Engine `f6178c6` mit ergänztem Messwerkzeug · Linux x86-64

**Die Engine läuft headless.** 59 Tests der Engine und drei Tests des Messwerkzeugs bestehen. Alle 16 Vergleichsaufgaben mit 49 Einzelteilen erfüllen die gesetzten Geometrietoleranzen gegenüber Blender 4.3.2. Die Skripte benötigen auf diesen Aufgaben **90,38 % weniger Tokens** als eigenständige Blender-Python-Skripte. Die Wahl der Vergleichsbasis beeinflusst das Ergebnis erheblich.

## Was bereits funktioniert

- Der Rust-Kern erzeugt Quader, Zylinder, Kegel und Kegelstümpfe, UV-Kugeln, Ikosaederkugeln, Kapseln, Tori und Rohre. Er verarbeitet Translationen, XYZ-Rotationen, nicht uniforme Skalierungen und Spiegelungen.
- Die CLI akzeptiert Kurzprogramme, striktes JSON v1, Dateien oder stdin. Vorlagen, lineare Reihen und radiale Wiederholung vermeiden ausgeschriebene Kopien. Die vier Rust-Generatoren `deck`, `rail`, `wheel` und `axle` erzeugen parametrisierbare Baugruppen.
- Vor der Freigabe prüft die Engine unter anderem Indizes, Entartungen, Duplikate, Kantenpaare, Flächenfächer, Komponenten, Orientierung und Selbstkontakte. Sie berechnet Fläche, Volumen, Geschlecht und Begrenzungsbox. Die Prüfung gilt je Hülle. Kontakt oder Überschneidungen zwischen eigenständigen Teilen sind möglich.
- OBJ, binäres STL, GLB 2.0 und glTF 2.0 mit eingebettetem Puffer werden exportiert. Bei f32-Ausgaben folgt eine Prüfung der gerundeten Geometrie. Ein Fehler lässt eine bestehende Zieldatei intakt.
- Der Sitzungsmodus akzeptiert gezielte Ersetzungen am aktuellen Entwurf. Die letzte gültige Ausgabe bleibt bei fehlgeschlagenen Korrekturen erhalten.
- Die optimierte Linux-Datei misst **1.331.144 Byte**. Die Engine selbst benötigt weder Blender noch Python. Nur der getrennte Blender-Vergleich nutzt dessen Python-Schnittstelle.

## Tokenmessungen

Gezählt wurde mit `tiktoken-rs 0.12.1` und `o200k_base`. Die Prozentwerte beruhen auf den Summen der 16 Aufgaben. Bei den eigenständigen Blender-Skripten sind Import und Initialisierung einer leeren Szene enthalten. Die Zeile für den reinen Modellierungscode lässt beides weg.

| Vergleich über 16 Aufgaben | Kanten | Bob | Blender | Einsparung gegenüber Blender |
| --- | ---: | ---: | ---: | ---: |
| Reiner Modellierungscode | 81 | 318 | 602 | 86,54 % |
| Eigenständige Skripte | 81 | 318 | 842 | **90,38 %** |
| Einzelaufrufe einschließlich Aufgaben und Antworten | 717 | 1.082 | 1.833 | 60,88 % |
| Einzelaufrufe mit je einer Korrektur | 1.198 | 1.928 | 3.421 | 64,98 % |
| Laufende Kanten-Sitzung gegenüber einzelnen Blender-Aufrufen | 513 | – | 1.833 | 72,01 % |
| Dieselbe Sitzung mit je einer Korrektur | 958 | – | 3.421 | 72,00 % |

**Einordnung.** Die ursprünglichen Kanten-Programme hatten 142 Tokens. Die Baugruppenaufgaben haben die Auswahl der Generatoren beeinflusst. Das Ergebnis mit 81 Tokens ist deshalb ein Wert auf dem Entwicklungskorpus. Die Skriptmengen von Bob sind statisch gezählt. Ein Bob-Lauf und eine unabhängige Bestätigung seiner Geometrie stehen aus.

Die Werkzeugzeilen modellieren einen festgelegten Nachrichtenaustausch. Für Einzelaufrufe gelten JSON-Argumente und normierte Antworten. Im Sitzungsversuch wurden die tatsächlichen Kanten-Antworten aufgezeichnet. Je Aufgabe wurde ein zusätzliches `?` am Ende als Syntaxfehler eingebracht und mit `^?=>` entfernt. **Alle 16 korrigierten GLBs waren bytegleich mit den fehlerfreien Einzelaufrufen.** Das 70–90-%-Ziel wird im Vergleich der unterschiedlichen Betriebsarten erreicht. Bei gleichen Einzelaufrufen bleibt es offen. Vollständige Modellkosten einschließlich interner Verarbeitung und freier Agentenentscheidungen sind damit nicht gemessen.

### Alle Aufgaben und Skript-Tokens

| Aufgabe | Kanten-Programm | Kanten | Bob | Blender eigenständig |
| --- | --- | ---: | ---: | ---: |
| Einheitswürfel | `b` | 1 | 4 | 27 |
| Zylinder | `c` | 1 | 8 | 25 |
| UV-Kugel | `s` | 1 | 6 | 26 |
| Torus | `t` | 1 | 13 | 25 |
| Balken | `b4 2 .5` | 6 | 10 | 31 |
| Kegelstumpf | `k1 3 .5` | 6 | 10 | 33 |
| Versetzte Kugel | `s.5@1 2 3` | 9 | 11 | 37 |
| Achteckprisma | `c2 .5 8` | 6 | 10 | 36 |
| Rohr | `p` | 1 | 10 | 49 |
| Kapsel | `a` | 1 | 49 | 100 |
| Würfelreihe | `b!5@x2` | 6 | 15 | 43 |
| Bolzenkranz | `c.1@x2!8` | 8 | 15 | 56 |
| Tisch | `deck4 1 .2 .1 .5` | 10 | 46 | 89 |
| Zapfenleiste | `rail7 .15 .5 .25` | 8 | 37 | 65 |
| Speichenrad | `wheel2 .5 .1` | 6 | 37 | 122 |
| Welle mit Stellringen | `axle.5 5 1 .5` | 10 | 37 | 78 |
| **Summe** | | **81** | **318** | **842** |

## Tests und geometrische Qualität

| Prüfung | Zwischenstand |
| --- | --- |
| Rust-Workspace | 59/59 bestanden, einschließlich 12 CLI-Prozesstests und einem ausführbaren Dokumentationsbeispiel |
| Separates Messwerkzeug | 3/3 bestanden |
| Rust-Versionen | Tests mit 1.85.0 und 1.100.1 auf Linux x86-64 bestanden |
| Parser | 9.600 deterministisch erzeugte Texte im Robustheitstest |
| JSON und Kurzsyntax | Bytegleiche Ausgabe für alle acht Grundformen in allen vier Formaten |
| Khronos glTF Validator 2.0.0-dev.3.10 | Erste GLB- und glTF-Probe jeweils ohne Fehler oder Warnungen |
| Geometrie gegen Blender 4.3.2 | 16/16 Aufgaben mit 49 Einzelteilen bestanden |
| Größter beidseitig abgetasteter Oberflächenabstand | 1,258 µm, Toleranz 10 µm |
| Größte Abweichung einer Boxecke | 1,157 µm, Toleranz 10 µm |
| Größte relative Volumenabweichung | 0,0000835 %, Toleranz 0,001 % |
| Größte relative Flächenabweichung | 0,0000557 %, Toleranz 0,001 % |

Der Vergleich liest Kanten-OBJ und die ausgewerteten Blender-Meshes ein. Geprüft werden geschlossene Einzelhüllen, Orientierung, Teilezahl und Geschlecht. Für den Abstand werden Vertices und Dreiecksschwerpunkte in beiden Richtungen gegen die jeweils andere Oberfläche geprüft. Die Stichprobe garantiert keinen maximalen Abstand an jeder möglichen Stelle. Abweichende Triangulierungen sind zulässig, wenn die Oberfläche übereinstimmt.

## Laufzeit und Speicher · nur Vorversuch

Je Programm und Aufgabe wurde ein Warmlauf verworfen und **eine einzige Messung** vom Prozessstart bis zum Ende einschließlich GLB-Export ausgeführt. Beide Programme waren an denselben logischen Kern eines AMD EPYC 7763 gebunden. Die GLBs aus den vier Fällen wurden erneut in Blender geladen und bestanden die geometrische Kontrolle.

| Aufgabe | Kanten in ms | Blender in ms |
| --- | ---: | ---: |
| Einheitswürfel | 1,403 | 2.213,296 |
| Versetzte Kugel | 5,730 | 3.016,545 |
| Rohr | 3,006 | 2.029,390 |
| Speichenrad | 4,728 | 2.026,623 |

Diese Einzelwerte enthalten Programmstart und Szeneneinrichtung. Sie erlauben keine belastbare Aussage über die Geschwindigkeit der Modellierungskerne. Die RSS-Messung mit `wait4` meldete bei allen kleinen Kanten-Szenen denselben Wert von 2.383.872 Byte. Eine Gegenprobe über `/proc` zeigte unterschiedliche Werte. Der Einfluss des Elternprozesses wird geprüft. Ein Speichervergleich ist noch offen.

## Recherche und Architektur

[Bob, Commit 05f67a6](https://github.com/Bndrwe/bob/tree/05f67a6bb4106685649a57d5128fc05738cc3a2a) verwendet Rattle, eine Pipeline-Sprache, Polygonnetze, lokale Boolesche Operationen mit BSP-Rückfall und einen CPU-Pathtracer. Im geprüften Stand wurde keine allgemeine Projektlizenz gefunden. Es wurde kein Bob-Quellcode übernommen.

Aus Bobs veröffentlichten Messdaten ergeben sich für den gesamten Prozess rund 184× Blender/Bob über alle 32 Aufgaben und 189× nach Ausschluss des anders konstruierten Schachbauern. Das sind Fremdmessungen. Bobs Diagramm bezeichnet die Zählung als o200k, der veröffentlichte Zähler nutzt einen regulären Ausdruck. Deshalb verwendet Kanten eigene Skripte und einen versionierten Tokenizer.

Die Rust-Architektur trennt `kanten-geom`, `kanten-io` und die CLI. `glam` übernimmt f64-Vektorrechnung, `robust` die Orientierungsprädikate, `libm` die Trigonometrie. Rayon und wgpu sind zurückgestellt. Es wurde keine Lizenz für das eigene Projekt festgelegt.

## Selbst ausprobieren

```sh
cargo build --release --locked
target/release/kanten spec
target/release/kanten 'wheel2 .5 .1' -o rad.glb
target/release/kanten 'c.1@x2!8' -s
cargo test --workspace --locked
cargo run --manifest-path tools/measure/Cargo.toml --release --locked -- tokens
```

## Offene Arbeiten

- Reproduzierbare Wiederholungsmessungen für Median, p95 und verlässliche Speicherdaten abschließen.
- Tokenverbrauch bei neuen Parametern prüfen und die Wirkung häufig wiederverwendeter Hilfen gesondert bewerten.
- Agentenanleitung und Abschlussbericht mit den endgültigen Werten ergänzen.
- Boolesche Mengenoperationen, Bevel, allgemeine Extrusion, Rendering, LOD und automatische Mesh-Reparatur bleiben spätere Meilensteine.

Im Projekt liegen die vollständigen Unterlagen in [Bob-Analyse](docs/bob.md), [Architektur](docs/architektur.md), [Roadmap](docs/roadmap.md) und [Messprotokoll](docs/benchmarks.md). Die Rohdaten stehen in [Tokens](benchmarks/tokens.json), [Sitzung](benchmarks/session.json) und [Geometrie](benchmarks/quality.json). Die [16 Eingaben](tools/measure/cases.json) enthalten die Programme aller drei Systeme.
