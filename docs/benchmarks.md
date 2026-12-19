# Theo · Reproduzierbare Messungen

Die [Ergebnisse](../Abschlussbericht.md) und die [Rohdaten](../benchmarks) gehören zum jeweils ausgewiesenen Stand. Tokenmessung, Qualitätskontrolle, Zeit und Speicher beantworten verschiedene Fragen. Zum Wiederholen im Projektverzeichnis beginnen. Die folgenden Befehle verwenden eine POSIX-Shell und schreiben eigene Ergebnisse unter `out`. Der normale Build und die Engine-Tests benötigen nur Rust und einen Linker.

## Vorbereitung

```sh
mkdir -p out
cargo build --release --locked
cargo test --workspace --locked
cargo test --release --workspace --locked
cargo build --manifest-path tools/measure/Cargo.toml --release --locked --bins
cargo test --manifest-path tools/measure/Cargo.toml --release --locked
bin=target/release/theo
m=tools/measure/target/release/theo-measure
"$bin" --version
"$m" --help
```

Der Modellierer benötigt Rust ab 1.85. Das separate Messprojekt benötigt Rust ab 1.95 und hat sein eigenes Lockfile. Gemessen wurde mit Rust 1.100.1 auf Linux x86-64. `--offline` funktioniert bei vorhandenem Cargo-Cache. Die zusätzlichen Programme `blender`, Node.js und npm dienen nur den jeweils genannten externen Prüfungen. Die Python-Eingaben im Vergleichskorpus sind ausführbare Programme. Nur die geprüften, fest eingebauten Beispiele verwenden.

## Korpora und Vergleichsbasis

[16 Entwicklungsfälle](../tools/measure/cases.json) enthalten je vier Grundformen, Aufgaben mit expliziten Maßen, prozedurale Aufgaben und Baugruppen. Der erste Satz hat die Auswahl der nativen Generatoren beeinflusst. [Acht weitere Fälle](../tools/measure/variants.json) wurden nach der Implementierung festgelegt und separat gemessen. Sie ändern alle vier Baugruppen einschließlich Segmentierung und ergänzen eine gedrehte Box, einen aufgestellten Torus, eine Reihe Kegelstümpfe und eine Spule. Beide Sätze sind eigenständig verfasst. Die zweite Gruppe ist weder ein verdeckter Test durch Dritte noch ein repräsentativer Marktquerschnitt.

Ein Fall enthält eine Kurzaufgabe, die Eingaben für alle drei Systeme und bei Baugruppen eine ausgeschriebene Theo-Fassung. Alle verwenden Meter und Z nach oben. Zählungen der Bob-Pipe-Eingaben beruhen auf dem geprüften [Sprachstand](bob.md). Ein passendes Bob-Programm stand nicht zur Ausführung bereit. Dessen Semantik, Oberflächen, Diagnosen und Laufzeiten bleiben hier unbestätigt. Es gibt keine Vermischung mit Bobs veröffentlichten Messwerten.

Der [Handwagen](../tools/measure/wagon.json) ist eine eigene Praxisprobe. Seine 106 Einzelteile, 7.524 Theo-Dreiecke und die [kommentierte Modellfassung](../examples/handwagen.theo) bilden die feste Referenz. Die Kurzaufgabe verweist auf diese bereits bekannte Geometrie. Die Kosten einer erstmaligen Beschreibung aller Maße sind daher ausgeklammert. Der Fall diente zur Entwicklung von Spiegelkopien, Einheiten und verketteten Mustern. Er wird separat berichtet. Die Aufgaben werden bei gemeinsamen Tokensummen nach ihrer tatsächlichen Länge gewichtet.

### Tokenzählung

```sh
"$m" tokens > out/tokens.json
"$m" tokens --variants > out/variant-tokens.json
"$m" tokens --wagon > out/wagon-tokens.json
"$m" session "$bin" > out/session.json
"$m" session "$bin" --variants > out/variant-session.json
"$m" session "$bin" --wagon > out/wagon-session.json
"$m" context "$bin" > out/context.json
printf 'wheel2 .5 .1' | "$m" count
```

`tiktoken-rs 0.12.1` zählt per `o200k_base` im Modus `ordinary`. Kein Schätzen nach Zeichen oder regulären Ausdrücken. Gezählt wird jede Nachricht separat. Skripte und Aufgaben aus JSON sind dekodierte UTF-8-Strings. Die Datei enthält auch die Bytezahlen. `count` berücksichtigt exakt stdin einschließlich eines eventuellen letzten Zeilenumbruchs. `context` misst dieses Verhalten für die CLI-Hilfe, den Skill, die nachladbaren Referenzen und das kommentierte Handwagenprogramm.

| Messfeld | Einbezogene Inhalte |
| --- | --- |
| `fragment` | Modellierungsrumpf, Blender mit vorhandenem `bpy` und leerer Szene |
| `script` | Selbstständige Modellierung. Blender enthält `import bpy` und `bpy.ops.wm.read_factory_settings(use_empty=True)` mit je einem Zeilenumbruch. Dateiausgabe und Programmstart sind der Aufrufebene zugeordnet. |
| `expanded` | Kosten derselben Baugruppe ohne Theo-Baugruppenbefehl. Beim Handwagen die bereits gekürzte Vorfassung mit `wheel` ohne Spiegelkopien, Millimeter und Musterketten. Unveränderte Fälle behalten ihren normalen Wert. |
| `first_try` | Gemeinsame Aufgabe `Export x.glb. ` plus Falltext, JSON-Argumente für einen separaten CLI-Start, genormte Antwort `{"ok":true}` |
| `one_retry` | Dieselbe Aufgabe einmal, zuerst ungültiger Aufruf mit zusätzlichem `?` am Skriptende, `{"err":"syntax","at":N}` mit vorheriger Skriptlänge in Bytes, dann korrekter Aufruf und Erfolg |
| `shared_first` und `shared_retry` | Sensitivitätsanalyse für alle drei Systeme. Ein gedachter, vorinstallierter Adapter übernimmt Szenenreset, Export und Ersetzungen. Identische JSON-Eingabehülle mit Zeilenumbruch, Modellierungsrumpf, genormte Antworten und bei einem Fehler `^?=>`. Einrichtung und Hilfscode werden hier für alle ausgeklammert. |

Im Einzelaufruf enthält das JSON-Array `argv` den Programmnamen und die Argumente. Theo erhält das Programm sowie `-o x.glb`. Bob erhält `eval --scene --out x.glb -` und den Text über `stdin`. Blender erhält `-b --factory-startup --python-expr` mit Modellierung und GLB-Export, `export_apply=True` bei Modifikatoren. Der [Zähler](../tools/measure/src/tokens.rs) zeigt die genauen Strings. Die Vereinheitlichung vermeidet, dass Blender-Konsolenprotokolle den Vergleich künstlich erhöhen. Die gezählten Einzelantworten sind modelliert. Sie sind keine vollständigen Aufzeichnungen der drei Programme.

Die [Sitzungsprobe](../tools/measure/src/session.rs) führt tatsächlich einen Theo-Prozess mit `-i -o x.glb` aus. Pro Szenario wird der Start einmal berechnet. Anfragen haben die JSON-Hülle `{"stdin":"…\n"}`, Antworten werden ohne abschließendes LF gezählt. Der definierte Fehler bleibt im Entwurf und wird nach der tatsächlichen Fehlermeldung mit `^?=>` korrigiert. Der Test vergleicht den GLB-Inhalt nach Erfolg, Fehler und Korrektur byteweise mit der einzeln erzeugten Referenz. Die Zusatzprobe zum Volumen liest bei bekannter ID einmal den ganzen Bericht und einmal nur diesen Wert. Ihre Kosten bleiben getrennt von den Exporten.

**Auswertung.** Einsparung = `100 · (1 − Summe Theo / Summe Referenz)`. Die Prozentwerte sind keine Mittelwerte einzelner Prozentzahlen. Die Sitzung gegenüber einzelnen Blender-Aufrufen vergleicht unterschiedliche Betriebsarten. Bei bereits eingerichteten gemeinsamen Werkzeugen sind die Felder `shared_*` aussagekräftiger. Diese Versuche messen weder freie Agentenentscheidungen noch alle Systemtexte, Nachrichten-Metadaten, Bilder, interne Modellverarbeitung oder echte API-Abrechnung. Das Lesen des Skills oder der Referenz kann den Vorteil kleiner Einzelaufgaben aufbrauchen.

### Geometrie und Zuverlässigkeit

```sh
"$m" verify "$bin" > out/quality.json
"$m" verify "$bin" --variants > out/variant-quality.json
"$m" verify "$bin" --wagon > out/wagon-quality.json
npm ci --prefix tools/validate --ignore-scripts --no-fund --no-audit
node tools/validate/check.cjs "$bin" > out/khronos.json
node tools/validate/check.cjs "$bin" --million > out/million.json
"$bin" -f examples/handwagen.theo --max-tris 8000 -o out/Handwagen.glb
blender -b --factory-startup --threads 4 --python-exit-code 1 \
  --python tools/measure/wagon_probe.py -- out/Handwagen.glb out/Handwagen.png
```

- `verify` vergleicht von Theo geschriebene und vom [Messprogramm](../tools/measure/src/verify.rs) wieder eingelesene OBJ-Geometrie mit ausgewerteten Blender-Netzen in Weltkoordinaten einschließlich Modifikatoren. Blender 4.3.2 trianguliert seine Flächen. Ohne Verschweißen müssen beide Seiten dieselbe Teilezahl und je Teil eine geprüfte positive, geschlossene Einzelhülle mit gleichem Geschlecht haben. Die Validierung verwendet auf beiden Seiten `theo-geom`, die Abstandsberechnung ist separat. Das ist keine unabhängige formale Verifikation des Geometriekerns.
- Teile werden per nächster Begrenzungsbox zugeordnet. Die Boxen der ausgewählten Teile sind innerhalb jeder Szene unterscheidbar. Zulässig sind höchstens `1e-5` m Abweichung der beiden Boxecken und der beidseitigen Oberflächenstichprobe. Jede Ecke und jeder Dreiecksschwerpunkt wird gegen die jeweils nächste Dreiecksfläche gemessen. Diese Stichprobe liefert keine kontinuierliche Hausdorff-Schranke. Fläche und Volumen dürfen jeweils höchstens `1e-5` relativ abweichen. Andere Triangulierungen ebener Deckflächen sind zulässig.
- Bei Baugruppen muss die explizite Theo-Alternative zusätzlich dieselbe Dreieckszahl und höchstens `1e-12` m Stichprobenabstand haben. Beide Systeme müssen den eingebrachten Syntaxfehler erkennen. Die bekannten Eingaben und eine einzige Fehlerklasse erlauben keine Prognose einer autonomen Agentenerfolgsquote.
- Der externe [Khronos-Validator](https://github.com/KhronosGroup/glTF-Validator) prüft 24 Vergleichsfälle, sechs Dateibeispiele einschließlich beider Handwagenfassungen und eine große Kugel mit 65.794 Vertices für den 32-Bit-Indexpfad in je zwei Formaten. Der Test scheitert bei Warnungen oder Fehlern. `--million` prüft zusätzlich die Grenze mit `s1 1000 501` als GLB. Ein Aufruf mit `s1 1000 502` darf diese Datei nicht verändern. Das separate Handwagen-Skript prüft beim Blender-Import auch Teilezahl, Dreiecke und äußere Grenzen. Für die Kontrollansicht fügt es ein Tonmaterial, Licht und Hintergrund hinzu. Diese Darstellung ist kein Renderer der Engine.

### Zeit und Speicher

```sh
cargo bench --no-run --bench kernel --locked
taskset -c 2 cargo bench --bench kernel --locked > out/kernel.json
taskset -c 2 "$m" process "$bin" > out/process.json
taskset -c 2 "$m" process "$bin" --blender > out/paired.json
taskset -c 2 "$m" process "$bin" --blender --wagon > out/wagon-paired.json
```

Die CPU-Nummer an die verfügbare Affinität anpassen. `taskset` ist ein Linux-Werkzeug. Für einen bloßen Funktionstest kann `--smoke` an `process` angehängt werden. Ein solcher Einzelwert reicht für einen Vergleich nicht aus.

**Im Prozess.** Der [Kernbenchmark](../benches/kernel.rs) verwirft drei Chargen und nimmt 31 Chargen pro Phase auf. Messwert ist die ganzzahlige Nanosekundenzahl je Operation einschließlich Freigabe des Resultats. `generate` erzeugt ein unvalidiertes, indiziertes Mesh. `clone_transform` umfasst Kopie, Drehung, nicht uniforme Skalierung mit Spiegelung und Verschiebung. `validate` prüft das bereits erzeugte Netz. `glb_with_f32_check` serialisiert die bereits validierte Szene in den Speicher inklusive nötiger f32-Nachprüfung. Keine Dateizugriffe in den Messschleifen. Der Test verwendet `black_box`. Phasen sind getrennte Versuche und keine additive Zerlegung des CLI-Prozesses.

**Änderung im Kern.** [Vorher](../benchmarks/kernel-before.json) und [nachher](../benchmarks/kernel-after.json) verwenden denselben Messaufbau am früheren Entwicklungsstand vor der Umbenennung. Die erste Messung verwendete den Geometriekern von `f6178c6` mit dem Benchmark aus `668c58c`, die zweite den optimierten Stand `668c58c`. Im lokalen Git-Verlauf sind diese Stände verfügbar. Die [aktuelle Messreihe](../benchmarks/kernel.json) ist davon getrennt.

**Gesamter Prozess.** Ein verworfener Warmlauf pro Programm und Aufgabe, danach 21 serielle Läufe je Fall. Die 16 Theo-Aufgaben, die vier Paare `cube`, `offset`, `pipe` und `wheel` sowie das Paar `wagon` haben getrennte Reihen. Bei den Paaren wechselt die Startreihenfolge. Alle Programme erben dieselbe Kernbindung. OpenMP, OpenBLAS und Blender sind auf einen Thread gesetzt. Temporäres Verzeichnis, vorhandener Dateisystem-Cache, kein bewusstes Leeren des Caches. Jeder gemessene Prozess startet neu. Kein `fsync`.

[Prozessmessung](../tools/measure/src/process.rs) und [kleiner Messprozess](../tools/measure/src/bin/theo-sample.rs) verwenden eine monotone Uhr von unmittelbar vor dem Start des Kindes bis zu seinem Ende. Einbezogen sind Programmstart, Szeneneinrichtung, Modellierung und GLB-Export. Theo prüft automatisch. Blender läuft mit `--factory-startup`, einem leeren Szenenreset, ausgewerteten Modifikatoren und ohne Export von Texturkoordinaten, Normalen oder Materialien. Dies ist ein Vergleich der jeweiligen Standardarbeit für die Geometrieausgabe. Er isoliert keine Modellierungskerne. Ein serverartig weiterlaufendes Blender hätte andere Kosten.

Das Kind meldet über `wait4` seine maximale residente Speichermenge. `wait4 0.2.0` rechnet KiB unter Linux in Bytes um. Der kleine Elternprozess vermeidet die große geerbte Untergrenze der ersten Messung. RSS bleibt ein Prozesswert einschließlich geteilter Seiten, ohne garantierte Summe über alle Unterprozesse. Keine Gleichsetzung mit Heap-Verbrauch. Separate Messung des Datei-Inhalts erfolgt außerhalb des Zeitfensters. Jede in der Paarmessung unterschiedliche GLB-Kombination einschließlich Warmlauf wird danach erneut in Blender geladen und geometrisch verglichen. Identische Dateien sind durch exakten Bytevergleich belegt.

Median und p95 sind geordnete Werte an den Positionen `ceil(0,50·n)` und `ceil(0,95·n)` mit Zählung ab eins. Die Dateien enthalten auch alle Rohwerte. Bei fehlerhafter Ausführung bricht das Werkzeug ab. Für neue Untersuchungen Abbruch, Ausschlussgrund und Zahl der Fehlversuche dokumentieren. Unvollständige Läufe nicht aus einem Zuverlässigkeitsnenner entfernen.

## Nächste Vergleichsstufe

Unabhängig formulierte Aufgaben vorab einfrieren, Referenzmaße und Budgets festlegen und weitere Fehlerklassen samt Zeitlimits zählen. Für Agenten alle tatsächlichen Tool-Aufrufe, Diagnosen, Korrekturen und erforderlichen Hilfstexte mit derselben Modellversion aufzeichnen. Für einen direkten Bob-Vergleich zuerst einen berechtigt nutzbaren, versionierten Build und seine Eingabesemantik prüfen. Erst gleichwertige Geometrie und Ausgabe zulassen, dann in derselben Umgebung messen. Zeit und Speicher über andere Hardware oder fremde Rohdaten hinweg erlauben hier keine Rangfolge.

## Ergänzung 0.2a · CPU-Kosten der Topologie

`cargo bench --locked --bench topology -- --save out/pc.json` ist ein eigener, plattformneutraler Cargo-Benchmark. Ohne `--save` schreibt er JSON in stdout. Im selben Verzeichnis wie `Cargo.toml` ausführen. `--save` erstellt bei Bedarf das Zielverzeichnis und ersetzt die angegebene Datei. Rust, Cargo und ein Linker genügen. Die [Cloud-Reihe](../benchmarks/v02a/topology.json) und [Umgebung](../benchmarks/v02a/environment.json) sind der Bezugspunkt für einen lokalen Vergleich.

- Drei Warmlaufblöcke, danach 31 Messblöcke. Zeit pro Operation in Nanosekunden einschließlich Freigabe des Ergebnisses. Median ist der 16. und p95 der 30. sortierte Wert. Aufbau der Ausgangsnetze und Schreiben der Ergebnisse liegen außerhalb der Messintervalle.
- `validate` prüft ein Rohnetz. `open_editor` kopiert einen bereits geprüften Körper und baut die Nachbarschaften auf. `open_split_commit` öffnet diesen Körper, halbiert die erste Kante von Dreieck 0 und prüft das Ergebnis. `clone_orient_validate` kopiert ein Netz mit jedem siebten Dreieck umgedreht und repariert es. Vor der Messung werden die erwartete Geometrie und die korrigierte Wicklung kontrolliert. Für Laufzeiten keine einzelnen Phasen voneinander subtrahieren.
- Parallel werden dieselben 64 unabhängigen Inspektionen einer Ikosaederkugel der Stufe 2 mit je 320 Dreiecken verteilt. Eine Messung beinhaltet Start und Ende der Threads und den Vergleich jedes Ergebnisses mit der Referenz. Eine einzelne Hüllenprüfung bleibt seriell. Die Anzahl der Threads folgt `available_parallelism()` bis maximal 32. Die Werte 1, 4, 8, 16, 32 und das lokale Maximum bis 32 werden verwendet, soweit verfügbar.
- Für einen vergleichbaren Lauf auf dem PC zuerst alle Builds abschließen, keine konkurrierende Last, gleiche Quellen, Lockfiles und Profile verwenden. Betriebssystem, Rust-Version, CPU, verfügbare Threads und etwaige `RUSTFLAGS` festhalten. Fünf Durchläufe unter eigenen Dateinamen zeigen Streuung. Beim Vergleichen die Einzelzeiten, gleichen Threadzahlen und maximalen Durchsatz getrennt ausweisen. Die CPU-Messung sagt nichts über GPU-Leistung aus.
- Die erste Datei heißt `topology.json`, die weiteren `topology-2.json` bis `topology-5.json`. Je Phase werden die fünf Mediane sortiert und der dritte genommen. Bei Durchsatz werden entsprechend die fünf `median_jobs_per_second` je Threadzahl ausgewertet. Für Lauf 2 wurde der Benchmark im späteren Projektpfad aus dem Git-Archiv frisch gebaut. Seine ausführbare Datei war bytegleich. Die niedrigeren Raten bleiben in der Auswertung.

Die frühere [Tokenbasis](../benchmarks/context.json) bleibt als Stand von 0.1 erhalten. Der Aufruf `tools/measure/target/release/theo-measure context target/release/theo` erzeugt die [erweiterte Messung](../benchmarks/v02a/context.json). Der Skriptwert `b/0 1` enthält keinen Zeilenumbruch. Werkzeugantworten enthalten den abschließenden Zeilenumbruch. Die drei Kosten für das Reparaturbeispiel beziehen sich auf die Antwort, ohne Eingabe, Werkzeugdefinition oder weitere Schritte.

## Windows und die Übergabe 0.2b

Die [gemeinsame Basislinie 0.2a](pc-0.2a.md) verwendet die unveränderten Tests und das damalige Programm auf beiden Systemen. Der getrennte [Messsatz für 0.2b](../benchmarks/v02b-pc) prüft neue Operatoren. Für diese gibt es keine Cloud-Referenz.

Im Theo-Verzeichnis unter PowerShell mit einer aktuellen stabilen Rust-Toolchain ausführen. `tools/measure` ist optional und benötigt Rust ab 1.95. Die Module zur Zeitmessung und zum Zählen von Tokens gehören zu diesem getrennten Workspace.

```powershell
New-Item -ItemType Directory -Force out | Out-Null
cargo build --locked --release
cargo build --locked --release --manifest-path tools/measure/Cargo.toml
$bin = (Resolve-Path 'target/release/theo.exe').Path
$measure = (Resolve-Path 'tools/measure/target/release/theo-measure.exe').Path
foreach ($i in 1..5) {
    cargo bench --locked --bench modeling -- --save "out/modeling-$i.json"
}
python tools/measure/resources.py tools/measure/target/release/theo-sample.exe $bin out/resources.json
& $measure context $bin > out/context.json
```

`modeling` bereitet beide Eingaben vor, prüft die erwarteten Volumina und misst die isolierte Operation einschließlich Ergebnisaufbau, der dafür nötigen Prüfungen und Freigabe. Drei Aufwärmblöcke und 31 Messblöcke pro Phase und Lauf. Der Median der fünf Laufmediane zählt. Der Prozessvergleich startet je Fall drei Aufwärmprozesse und elf gemessene CLI-Prozesse mit `-m v`. `wait4` 0.2.0 verwendet unter Windows `PeakWorkingSetSize` in Bytes. Die Messung schließt den Start und das Beenden des Kindprozesses ein. Sie erfasst weder exklusiven Speicherbesitz noch einen isolierten Beitrag der Ganzzahlbibliothek.

Der Belastungstest nutzt bis zu 32 Threads für unabhängige Paare. Ein Index bestimmt den Zufallszustand für einen Fall. Jeder Fall berechnet die drei Operationen einschließlich beider Reihenfolgen und prüft jede Ergebnishülle nochmals. Einzelne Fälle können mit `THEO_SET_START` und `THEO_SET_CASES=1` wiederholt werden. Test und Zeitmessung getrennt ausführen.

```powershell
$env:THEO_SET_CASES = '65536'
try {
    cargo test --release --locked -p theo-geom --test sets
} finally {
    Remove-Item Env:THEO_SET_CASES
}
```

Für die folgenden unabhängigen Prüfungen müssen Node, npm, Python und Blender aufrufbar sein. In `tools/validate` gilt das eigene npm-Lockfile. Die Blender-Prüfung läuft in einem neuen Hintergrundprozess. Sie prüft die reale GLB-Datei auf Hüllenzahl, konsistente Kanten und Fächer, Euler-Charakteristik, Fläche und vorzeichenbehaftetes Volumen.

```powershell
npm ci --prefix tools/validate --ignore-scripts --no-audit --no-fund
node tools/validate/check.cjs $bin > out/khronos.json
node tools/validate/check.cjs $bin --million > out/million.json
blender -b --factory-startup --disable-autoexec --python-exit-code 1 --python tools/measure/check_v02b.py -- $bin out/roundtrip.json
& $measure verify $bin > out/verify-base.json
& $measure verify $bin --variants > out/verify-variants.json
& $measure verify $bin --wagon > out/verify-wagon.json
```

Für die drei Sitzungsberichte `verify` durch `session` ersetzen und neue Ausgabepfade wählen. Die Skriptkosten für die bisherigen 25 Aufgaben und die Kosten der acht zusätzlichen Modellierungsanfragen sind getrennt zu lesen. Die neue Messung enthält weder eine gleichwertige Skriptreihe in Blender-Python für die neuen Operationen noch vollständige Agentendialoge.

## Sprache, Material und Sitzungen ab 0.3

Die [Abnahme](ergebnisse-0.3.md) verwendet die [24 Eingaben](../tools/measure/language.json) und [separat archivierte Ergebnisse](../benchmarks/v03-pc). Alle Befehle beginnen im Theo-Ordner. PowerShell 7 schreibt hier UTF-8. Für `$old` die EXE aus dem Windows-Paket 0.2b in `out/theo-v02b.exe` bereitstellen oder den betreffenden Stand separat bauen. Sie wird nur beim Versionsvergleich benötigt. Der Engine-Build und die Rust-Tests funktionieren auch ohne diese Vergleichsdatei.

```powershell
New-Item -ItemType Directory -Force out/v03 | Out-Null
cargo build --release --locked
cargo build --release --locked --manifest-path tools/measure/Cargo.toml
$bin = (Resolve-Path target/release/theo.exe).Path
$m = (Resolve-Path tools/measure/target/release/theo-measure.exe).Path
& $m context $bin > out/v03/context.json
python tools/measure/check_v03_context.py $m $bin out/v03/context.json > out/v03/guide-costs.json
& $m language $bin > out/v03/language.json
& $m surfaces $bin > out/v03/surfaces.json
python tools/measure/check_v03_cache.py $bin --rounds 3 > out/v03/cache.json
$old = (Resolve-Path out/theo-v02b.exe).Path
python tools/measure/check_v03_migration.py $old $bin --workers 24 > out/v03/migration.json
```

`language` vergleicht pro Aufgabe drei Programme mit dem vorgegebenen JSON-Graphen. Ein laufender Prozess exportiert die Modelle. Er muss bei der vorbereiteten falschen Eingabe die richtige Diagnose liefern, die Datei und die vorherige Dreieckszahl erhalten und nach genau einer Ersetzung die ursprüngliche GLB wiederherstellen. Die Protokollkosten zählen die Aufgabenbeschreibung, eine JSON-Darstellung der Eingabezeile einschließlich Zeilenende und die echte Antwort ohne Zeilenende. Die 17 Tokens für den einmaligen Start sind getrennt ausgewiesen. Die Kurz- und Langform werden jeweils einzeln gezählt. `surfaces` benötigt Blender im Suchpfad und prüft unabhängig davon die Geometrie gegen die Blender-Skripte.

`check_v03_context.py` zählt die tatsächlich gespeicherten Dateien über die Standardeingabe nach. Der Build des Messwerkzeugs muss vor dem Aufruf von `context` abgeschlossen sein. Die Prüfung meldet sowohl eine veraltete Binärdatei mit eingebetteten Texten als auch einen veralteten Bericht. Sie erfasst zusätzlich die Kosten der v3-Anleitung und der einzelnen Hilfsbefehle.

`check_v03_cache.py` startet je Runde zwei unabhängige Sitzungen in wechselnder Reihenfolge. Die erste Zeile baut das Getriebe komplett auf. Sieben Änderungen betreffen Achsposition, Fenster und Bund. Gemessen wird ab dem Schreiben der jeweiligen Zeile bis zur Antwort einschließlich der geprüften GLB-Ausgabe. Prüfsumme und `?cache` liegen außerhalb der Zeitmessung. Die Beschleunigung ist die Summe der Medianzeiten ohne Speicher geteilt durch die Summe mit Speicher. Wer einen anderen Prozessor oder Datenträger nutzt, sollte die Zeiten neu erheben. Bytegleichheit ist ein separates Kriterium.

Für die folgenden Aufrufe gilt die Installation des Validators wie im Abschnitt zu 0.2b. `check_v03.py` prüft Hüllen und Zahnradabstände nach dem Import. `drive_probe.py` erzeugt auf Wunsch die Kontrollansicht. Die Geometrie stammt ausschließlich aus der geladenen Datei. Für die dokumentierte Windows-Ansicht lief Cycles mit `--optix` als letztem Argument. Ohne diese Option rendert das Skript auf der CPU. Es wird keine Blender-Datei geöffnet oder gespeichert.

```powershell
node tools/validate/check.cjs $bin > out/v03/khronos.json
node tools/validate/check.cjs $bin --million > out/v03/million.json
blender -b --factory-startup --disable-autoexec --python-exit-code 1 --python tools/measure/check_v03.py -- $bin out/v03/roundtrip.json
blender -b --factory-startup --disable-autoexec --python-exit-code 1 --python tools/measure/check_v02b.py -- $bin out/v03/roundtrip-v02b.json
& $bin -f examples/getriebe.theo -o out/v03/getriebe.glb -m t
blender -b --factory-startup --disable-autoexec --python-exit-code 1 --python tools/measure/drive_probe.py -- out/v03/getriebe.glb out/v03/getriebe.png
```

Die 25 früheren Aufgaben lassen sich mit `verify` und `session` wie im vorigen Abschnitt prüfen. Für die erweiterten Tests den folgenden Block in einem neuen PowerShell-Prozess ausführen. `*_START` ist jeweils der erste Fallindex, `*_CASES` die Anzahl. Die archivierten Geometrieläufe sind in zwei unmittelbar aneinander anschließende Bereiche pro Reihe geteilt. Die Standardtests wählen ohne diese Variablen kurze Ausschnitte. Einen einzelnen Fall kann man mit dem betreffenden Anfangsindex und der Anzahl 1 wiederholen.

```powershell
$env:THEO_LANG_CASES = '2097152'
cargo test --release --locked --bin theo language::fuzz -- --nocapture
if ($LASTEXITCODE) { throw 'Parser' }
foreach ($suite in @(
    @('chain_cells','CHAIN',262144),
    @('chain_oblique','OBLIQUE',65536),
    @('sets','SET',65536)
)) {
    $target = $suite[0]
    $key = 'Env:THEO_' + $suite[1]
    Set-Item -Path ($key + '_CASES') -Value $suite[2]
    foreach ($first in @(0,$suite[2])) {
        Set-Item -Path ($key + '_START') -Value $first
        cargo test --release --locked -p theo-geom --test $target
        if ($LASTEXITCODE) { throw $target }
    }
}
```

Bei `chain_cells` dient ein ganzzahliges, unabhängig aufgebautes Zellraster als Referenz für Volumen und Oberfläche nach drei und vier Verknüpfungen. `chain_oblique` und `sets` prüfen Mengenidentitäten und die resultierenden Netze. Die Zeiten in [environment.json](../benchmarks/v03-pc/environment.json) protokollieren die Testdauer einschließlich gleichzeitig möglicher anderer Arbeiten. Für einen Leistungsvergleich gelten die eigens dafür erhobenen Zeitreihen.


## Theo 0.4 · Bilder und gestaltete glTF-Dateien

Für den exakten Vergleich der drei Sitzungsberichte in der [CI-Datei des eigenständigen Pakets](../.github/workflows/ci.yml) gelten die vor 0.4 archivierten Ergebnisse aus [0.3](../benchmarks/v03-pc). Die älteren Dateien im Hauptordner `benchmarks` bleiben historisch erhalten. Bei den separaten Volumenabfragen änderten sich die letzten Dezimalstellen bereits in [0.2b](ergebnisse-0.2b.md). Die Windows-Berichte von 0.2b, 0.3 und 0.4 sind in allen drei Reihen bytegleich. Die CI-Datei liegt unter `tools/theo` und wird in einem übergeordneten Repository an dieser Stelle nicht automatisch als Ablauf im Repository-Stamm eingerichtet.

Den [Abnahmeplan](plan-0.4.md) und die [Ergebnisse](ergebnisse-0.4.md) mit den [Rohdaten](../benchmarks/v04-pc) zusammen lesen. Voraussetzungen für die folgenden PowerShell-Befehle sind ein aktuelles Release-Build, das separat gebaute Messprogramm, Python 3, für die externen Vergleiche Blender, Node mit `npm ci --prefix tools/validate --ignore-scripts` und für die Migration ein gesichertes Theo 0.3.0 unter `out/theo-v03.exe`. Die Bildprüfung selbst braucht nur die Python-Standardbibliothek und Theo.

```powershell
New-Item -ItemType Directory -Force out/v04 | Out-Null
cargo build --release --locked
cargo build --manifest-path tools/measure/Cargo.toml --release --locked
$bin = (Resolve-Path target/release/theo.exe).Path
$m = (Resolve-Path tools/measure/target/release/theo-measure.exe).Path
$sample = (Resolve-Path tools/measure/target/release/theo-sample.exe).Path
$env:THEO_TRACE_PROFILE = '1'
$env:THEO_ENERGY_PROFILE = '1'
cargo test --locked --release -p theo-render --lib -- --nocapture --test-threads=1
Remove-Item Env:THEO_TRACE_PROFILE,Env:THEO_ENERGY_PROFILE
python tools/measure/check_v04_images.py $bin out/v04/frames
python tools/measure/check_v04_migration.py out/theo-v03.exe $bin --workers 24
node tools/validate/check.cjs $bin
node tools/validate/check.cjs $bin --styled
node tools/validate/check.cjs $bin --million
node tools/validate/check.cjs $bin --million --styled
blender -b --factory-startup --disable-autoexec --python-exit-code 1 --python tools/measure/check_v04_import.py -- $bin out/v04/import.json
python tools/measure/check_v04_cost.py $bin $m out/v04/color.json --blender blender.exe
python tools/measure/check_v04_limits.py $bin out/v04/limits.json --sample $sample
python tools/measure/check_v04_speed.py $sample $bin out/v04/speed.json
```

Für den Compilervergleich zusätzlich `cargo +1.85.0 build --locked --release --target-dir target/msrv` ausführen. `python tools/measure/compare_v02b.py target/release/theo.exe target/msrv/release/theo.exe --workers 24` vergleicht die Modellaufträge. Mit `python tools/measure/check_v04_images.py target/msrv/release/theo.exe out/v04/msrv-frames` in ein eigenes Verzeichnis rechnen. Dann `images.json` und die neun PNGs mit den Dateien in `out/v04/frames` byteweise vergleichen.

Die letzten beiden Messungen möglichst ohne andere Last ausführen. `check_v04_limits.py` funktioniert auch ohne `--sample` mit rein funktionaler Prüfung. Die Leistungsreihe startet für jede Messung einen getrennten Theo-Prozess. Ein Warmdurchlauf je Variante wird verworfen. Die Folge der Threadzahlen wechselt zwischen aufsteigend und absteigend. Alle Wiederholungen eines Auftrags müssen denselben SHA-256-Wert des PNG liefern. Die Kennzahl `primary_million_per_sec` teilt die Primärstrahlen durch die komplette Prozesszeit. Schatten- und Folgestrahlen stehen nicht im Zähler.

Die [Bildprüfung](../tools/measure/check_v04_images.py) liest die PNGs mit [einem unabhängigen Decoder](../tools/measure/read_png.py). Sie trennt analytische Erwartungen, Gleichheit zwischen Threadzahlen, visuelle Referenzen und den Vergleich mit einer höher abgetasteten Szene. Die Option `--bootstrap` ist ausschließlich zum Erzeugen neuer Vergleichskandidaten vorgesehen. Die Abnahme verwendet die festgehaltenen [Referenzen](bilder04) ohne diese Option. Der [Blender-Vergleich](../tools/measure/check_v04_import.py) verwendet die importierte Kamera, eine zweite Strahlsuche, die importierten Flächenecken und die tatsächlich eingebetteten Texturen.

Die [Eingabeaufgaben](../tools/measure/visual_tasks.json) und die [acht weiteren Kontrollen](../tools/measure/visual_controls.json) liegen getrennt. Das [Kostenskript](../tools/measure/check_v04_cost.py) zählt benötigte Dateien einschließlich Kommentaren und Antworten gesondert. Es führt zusätzlich sechs unabhängige [Blender-Programme](../tools/measure/color_programs.py) aus und vergleicht ihre unbeleuchteten Farbbilder. Eingebettete Hilfetexte und Dateien werden wie bei 0.3 mit `theo-measure context` und `check_v03_context.py` gegengeprüft. Zur 0.4-Bildanleitung und zur Himmelsuhr stehen die separat gezählten Werte in [color.json](../benchmarks/v04-pc/color.json).

## Theo 0.5 · Zielprüfung, Abbrüche und Parallelität

Die [festgelegten Aufgaben](plan-0.5.md) und der [erste Lauf](../benchmarks/v05-pc/agent) bleiben unverändert. Wer die inzwischen bekannten Fälle wiederholt, verwendet ein neues Ausgabeverzeichnis. Die Aufrufe gehen vom Wurzelverzeichnis von Theo und einer gebauten Release-CLI aus. Unter Windows ggf. `.exe` an den Namen anhängen. Die Prüfung benötigt Python ab 3.10 ohne zusätzliche Python-Pakete.

```sh
cargo build --release --locked
cargo build --manifest-path tools/measure/Cargo.toml --release --locked --bins
cargo test --release --locked --test agent --test skill
mkdir -p out/recheck
python3 -B tools/measure/check_v05_contract.py target/release/theo tools/measure/target/release/theo-measure --cases tools/measure/heldout_v05.json -o out/recheck/agent
python3 -B tools/measure/check_v05_mcp.py target/release/theo -o out/recheck/mcp.json
python3 -B tools/measure/check_v05_dev.py target/release/theo --n 128 --seed probe-0105 -o out/recheck/dev.json
python3 -B tools/measure/check_v05_time.py target/release/theo examples/agent -o out/recheck/lok-time.json
```

Der Vertragstest prüft die Dateisumme, zeichnet die erste Antwort jedes Auftrags auf und testet sämtliche vorgeschlagenen Zustände anschließend mit einer neuen CLI-Prüfung. Das zählt auch die Rückschritte. Er misst die kompakten und die ausführlichen Antworten getrennt und prüft den realen MCP-Dialog. Der eigenständige Adaptertest sendet zusätzliche fehlerhafte Anfragen. Die Laufzeit der Werklok ist der Median von 21 vollständigen Aufrufen nach drei Warmläufen. Für die Zeit innerhalb der CLI gibt `--trace -s` den Messzeitpunkt jeder geprüften Szene an. Bilder zu Präsentationszwecken entstehen außerhalb der Messung.

Für die folgenden Befehle ist `theo04` ein getrennt gebauter Vorgänger aus dem 0.4-Stand. Die Blender-Prüfungen brauchen eine im Pfad erreichbare Blender-Installation. Die externe glTF-Prüfung verwendet das oben eingerichtete Node-Modul. Die Messdaten zu den beiden Programmversionen werden mit identischen Eingaben abwechselnd erhoben.

```sh
python3 -B tools/measure/check_v05_migration.py out/theo04 target/release/theo --workers 16
python3 -B tools/measure/check_v05_speed.py out/theo04 target/release/theo -n 31 -o out/recheck/speed.json
python3 -B tools/measure/check_v05_speed.py target/release/theo --jobs 1 2 4 8 12 16 24 32 --cases posts wagon cogs clock rack -n 15 -o out/recheck/workers.json
python3 -B tools/measure/check_v05_wagon.py out/theo04 target/release/theo tools/measure/target/release/theo-measure out/recheck/paired
node tools/validate/agent.cjs target/release/theo out/recheck/lok
blender -b --factory-startup --disable-autoexec --python-exit-code 1 --python tools/measure/check_v05_lok.py -- out/recheck/lok out/recheck/import-agent.json
```

`check_v05_speed.py` misst ausschließlich Theo. `check_v05_wagon.py` startet je ein Theo und ein Blender für jedes Messpaar über eine gemeinsame Schranke. Die Zeiten umfassen die Antwort bis zum Controller. Die zusätzliche Blender-Variante aus [wagon_data.py](../tools/measure/wagon_data.py) verwendet geteilte Netze. Den Dateiexport immer getrennt vom reinen Aufbau bewerten. Der Befehl `theo-measure compare` importiert die gespeicherten GLBs in einer Arbeitskopie für die geometrische Gegenprobe. Die [Ergebnisse](ergebnisse-0.5.md) grenzen die Aussagekraft der unterschiedlichen Versuche ein.
