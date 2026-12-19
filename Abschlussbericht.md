# Theo 0.1.0 · Recherche, Umsetzung und Messwerte

> Historischer Entwicklungsbericht. Aktuelle Version und Lizenz stehen im [README](README.de.md) und in der [Lizenzdatei](LICENSE).

**19. Dezember 2026 · lokaler Entwicklungsstand · Linux x86-64**

**Theo erzeugt und prüft 3D-Modelle direkt in Rust.** Die CLI exportiert OBJ, binäres STL, GLB und glTF 2.0. Alle 25 eigenen Modellierungsaufgaben mit zusammen 188 Teilen bestehen den Vergleich mit Blender 4.3.2 innerhalb der festgelegten Toleranzen. Ein zusätzlicher Grenzfall mit einer Million Dreiecken besteht die externe Formatprüfung.

**Das Tokenziel ist noch offen.** Die 16 ursprünglichen Aufgaben erreichen 90,38 % weniger Skript-Tokens gegenüber eigenständigem Blender-Python. Acht neue Varianten erreichen 77,16 %. Beim Handwagen mit 106 Teilen sinkt der Vorteil auf 50,91 %. Über alle Skripte ergibt sich eine Einsparung von **75,56 %**. Für einen fairen Vergleich der gesamten Agentenkosten fehlen noch echte, frei ausgeführte Agentensitzungen. Die weiter unten ausgewiesenen Werkzeugverläufe sind kontrollierte Versuche.

Der Name **Theo** geht auf den Vorschlag im Projektgespräch zurück. Das Programm heißt `theo`. Für das lokale Cargo-Paket wurde `theo3d` gewählt, da [theo auf crates.io](https://crates.io/crates/theo/0.1.0) zu einem anderen Grafikprojekt gehört. Die technische Namenssuche ersetzt keine Markenprüfung. Der [Zwischenbericht von 10:16 UTC](Zwischenbericht.md) bleibt unter dem damaligen Arbeitsnamen Kanten unverändert. Für aktuelle Befehle und Zahlen gilt dieser Bericht.

![Kontrollansicht des mit Theo modellierten Handwagens](docs/handwagen.png)

*Der Handwagen aus [dem kommentierten Programm](examples/handwagen.theo) hat 106 Teile und 7.524 Dreiecke. Die [Kurzfassung](examples/handwagen-kurz.theo) erzeugt dieselben Oberflächen innerhalb der Messtoleranz. Blender hat die GLB zur Sichtkontrolle wieder eingelesen. Die matte Farbe, der Boden und das Licht gehören nur zur [externen Kontrollansicht](tools/measure/wagon_probe.py). Theo selbst enthält noch keinen Renderer.*

## 1. Sofort ausprobieren

Zum Bauen genügen Cargo, Rust ab 1.85 und ein nativer Linker. Die aufgelösten Abhängigkeiten stehen im Lockfile. Nach dem Build benötigt der Modellierer weder Blender noch Python, Node.js oder GPU-Treiber.

```sh
cargo build --release --locked
target/release/theo --version
target/release/theo spec wheel
target/release/theo 'wheel2 .5 .1' -o rad.glb
target/release/theo 'mm;p6 3 12 24!6@x20!4@y20' -m t -o raster.glb
target/release/theo -f examples/handwagen.theo --max-tris 8000 -o wagen.glb -m t
```

Der Rasterauftrag erstellt 24 Rohre mit 4.608 Dreiecken. Der Handwagen meldet `7524`. Ohne `-o` wird nur geprüft. Im entpackten Linux-Paket lautet der Pfad `./theo`. Der Quellstand enthält die [README](README.md), den [Codex-Skill](skills/theo/SKILL.md), die [vollständige Sprachreferenz](skills/theo/references/sprache.md) und den [Vertrag für JSON, Messwerte und Fehler](skills/theo/references/protokoll.md).

## 2. Recherche zu Bob

Untersucht wurde [Bndrwe/bob am Commit 05f67a6bb4106685649a57d5128fc05738cc3a2a](https://github.com/Bndrwe/bob/tree/05f67a6bb4106685649a57d5128fc05738cc3a2a). Die [Einzelanalyse](docs/bob.md) verlinkt auf die genauen Quellen. Die Prüfung umfasst Architektur, Sprachimplementierung, Operatoren, formale Verträge, CLI, Skill, Messskripte und veröffentlichte Rohdaten.

**Rechte.** Im untersuchten Git-Baum mit 185 Einträgen war keine allgemeine Projektlizenz erkennbar. GitHub meldete `license: null`. Auch die geprüften Moduldateien und die README ergaben keine pauschale Übernahmeerlaubnis. Für Theo wurden keine Bob-Quellen, Tests, Modelle, Beweise, Skill-Texte oder Messdateien kopiert. Alle Implementierungen und Vergleichseingaben sind eigenständig verfasst. Die öffentliche Release-Liste lieferte zum Prüfzeitpunkt kein verwendbares Binärpaket. Es gab keinen eigenen Bob-Lauf.

**Architektur.** Bob wird in Anthropics Rattle mit Bazel gebaut. Seine Agentensprache Bob-Pipe verwendet Namen, Pipelines, Funktionen, Ausdrücke, Listen und Platzierungen. Die Engine verarbeitet Polygonnetze, unterstützt Profil- und Pfadoperationen, Bevel, Solidify, Subdivision, Gelände und Boolesche Operationen. Die CSG-Strategie kombiniert lokale Versuche, Triangulierung und einen BSP-Rückfall. PBR, prozedurale Materialien, Kameras, Licht und CPU-Pathtracing reichen deutlich über den aktuellen Umfang von Theo hinaus.

**Prüfbarkeit.** Bobs formale Verträge betreffen bestimmte Operationen und Invarianten, darunter die gerichteten Kantenpaare. Für beliebige Dreiecksflächen sind auch einzelne zusammenhängende Vertex-Fächer und unerlaubte Selbstkontakte relevant. Diese Prüfungen gehören in Theo zum Freigabepfad. Zudem exportiert Theo sämtliche angegebenen Teile. Bobs CLI braucht dafür `--scene`. In Bobs Skill und CLI fand sich eine Abweichung beim Mehrteile-Antwortformat. Theo testet deshalb Ausgaben über den realen Prozess.

### Bobs veröffentlichte Benchmarks nachgerechnet

Die folgenden Angaben stammen ausschließlich aus [Bobs Daten](https://github.com/Bndrwe/bob/blob/05f67a6bb4106685649a57d5128fc05738cc3a2a/bench/results/blender.json). Sie wurden auf einem anderen Rechner mit Blender 4.0.2 und einem früheren Bob-Build erhoben. Geometrisches Mittel der pro Fall veröffentlichten Zahlen, je fünf Läufe nach einem Warmlauf.

| Fallauswahl | Bob gesamt | Blender gesamt | Blender/Bob gesamt | Blender/Bob Modellzeit |
| --- | ---: | ---: | ---: | ---: |
| Alle 32 Aufgaben | 3,411 ms | 627,419 ms | 183,94× | 19,64× |
| 31 ohne `chess_pawn` | 3,319 ms | 628,954 ms | 189,48× | 22,19× |

Die Auswahl erklärt die unterschiedlichen Faktoren. Beim Schachbauern verwenden die Programme verschiedene Modellierungsverfahren. Auch andere Fälle weichen in Auflösung und Konstruktion ab. Nach Reimport und Verschweißen lagen 29 von 32 Blender-Volumina innerhalb von 0,5 % zu Bob. Bei 31 von 32 stimmte die Komponentenzahl überein. Das Diagramm nennt o200k, der [veröffentlichte Zähler](https://github.com/Bndrwe/bob/blob/05f67a6bb4106685649a57d5128fc05738cc3a2a/bench/blender_bench.py#L68-L73) verwendet einen regulären Ausdruck. Aus diesen Fremddaten lässt sich kein belastbares Geschwindigkeits- oder Tokenranking für Theo ableiten.

## 3. Eigenständige Architektur

| Teil | Zuständigkeit |
| --- | --- |
| `crates/geom` · `theo-geom` | Reine f64-Geometrie, Primitive, Baugruppen, Transformationen, Topologie, Selbstkontakte und Messwerte |
| `crates/io` · `theo-io` | Geordnete, benannte Hüllen, Präzisionsprüfung und Formatkodierung in einen Schreibpuffer |
| `src` · Paket `theo3d`, CLI `theo` | Kurzsprache und JSON v1, gemeinsamer Ausführungsplan, Budgets, gezielte Messwerte, Korrektursitzung und Dateiveröffentlichung |
| `benches`, `tests` und Tests der Crates | Messung einzelner Phasen, API-, Prozess-, Format- und Regressionstests |
| `tools/measure` und `tools/validate` | Separates Rust-Messprojekt, Blender-Vergleiche, externer Khronos-Validator |
| `examples`, `skills/theo`, `docs`, `benchmarks` | Eingaben, Agentenbedienung, Entscheidungsprotokoll und nachrechenbare Daten |

Die [Architekturentscheidungen](docs/architektur.md) halten die Abwägungen und Grenzen fest. Die [Abhängigkeitsliste](docs/abhaengigkeiten.md) enthält Versionen, Lizenzangaben und Rust-Mindestversionen. Geprüft wurden unter anderem die Feature-Grenzen, bevor die Bibliotheken eingebunden wurden.

- `glam` für f64-Vektoren und Matrizen, `libm` für Trigonometrie, `robust` für adaptive Vorzeichenentscheidungen. Vierteldrehungen verwenden exakte Achsenwerte.
- `clap` mit begrenzten Features, `serde`, `serde_json` und `serde_path_to_error` nur an den Protokoll- und Exportgrenzen. `base64` für die eigenständige glTF-Textdatei, `tempfile` für die Veröffentlichung im Zielverzeichnis.
- Rayon und wgpu wurden bis zu einem nachgewiesenen Bedarf zurückgestellt. Der Modellierer hängt weder vom Tokenvokabular noch von den Vergleichsprogrammen ab. Eigene Rust-Crates verbieten `unsafe`.
- Die Arbeitsbereiche enthalten 32 externe Paketversionen für die Engine und 37 für das optionale Messprojekt einschließlich gemeinsamer und plattformspezifischer Pakete. Das Projekt wurde lokal entwickelt. Eine eigene Veröffentlichungslizenz wurde nicht gewählt.

## 4. Implementiert und geprüft

**Formen und Platzierung.** Quader, Zylinder, Kegel einschließlich Stumpf, UV-Kugel, Ikosaederkugel, Kapsel, Rohr und Torus. Die vier Rust-Generatoren `deck`, `rail`, `wheel` und `axle` liefern parametrisierte Einzelteile. Vorlagen, verkettete Reihen, radiale Muster und Spiegelkopien vermeiden ausgeschriebene Wiederholungen. `mm;` und `cm;` setzen die Längeneinheit eines Kurzprogramms. Intern und in den Messwerten gelten Meter, Z nach oben, ein rechtshändiges Koordinatensystem und Winkel in Grad.

**Geometrie.** Ein veränderliches `Mesh` erhält erst nach erfolgreicher Prüfung den Typ `Solid`. Geprüft werden Grenzen und Endlichkeit, Indizes, Entartungen, Duplikate, unbenutzte Punkte, Randkanten, Mehrfachkanten, Wicklung, Kantenkomponenten, Vertex-Fächer, Orientierung und Selbstkontakte. Flächen und signierte Volumina werden kompensiert aufsummiert. Begrenzungsbox und topologisches Geschlecht beziehen sich auf das polygonale Ergebnis. Die Prüfung gilt je geschlossener Einzelhülle. Zwischen verschiedenen Teilen sind Kontakt, Überschneidungen und Lücken möglich. Eine Baugruppe hat deshalb kein automatisch aufsummiertes Vereinigungsvolumen.

**Export.** OBJ erhält f64-Koordinaten als Dezimaltext. STL ist binär mit aus der gerundeten Fläche berechneten Normalen. GLB und glTF 2.0 nutzen indizierte Dreiecke und drehen nach Y oben. Bei f32-Rundung prüft die Engine die veränderte Geometrie erneut. Kollaps, Umklappen oder mehr als 0,1 % relative Änderung von Fläche oder Volumen führen zur Ablehnung. Das ersetzt keine feinere lokale Fertigungstoleranz. Das Ziel wird erst nach erfolgreichem Schreiben der temporären Datei ersetzt.

**Schranken.** 8 MiB je Auftrag, maximal 256 Teile, 256 Vorlagen, 128 Transformationen pro expandiertem Teil, je eine Million Punkte und Dreiecke pro Szene sowie 32 Millionen überlappende Dreiecksboxpaare pro Hüllenprüfung. Ein engeres Dreiecksbudget ist mit `--max-tris` möglich. Bei Überschreitung meldet Theo einen Fehler. Es findet keine automatische Verringerung der Auflösung statt.

**Korrektur.** Eine Sitzung verarbeitet den letzten Entwurf getrennt von der letzten gültigen Ausgabe. Ein fehlerhafter Eingriff verändert weder die gültige Datei noch die abfragbaren Messwerte. Eine eindeutig adressierte Textänderung kann anschließend den Entwurf reparieren.

```sh
printf '%s\n' 'hub:p1 .8' '^.8=>1.2' '^1.2=>.7' '?hub.g' | target/release/theo -i -o hub.glb
```

Der Verlauf ergibt 256 Dreiecke, einen Fehler für den zu großen Innenradius, wieder 256 Dreiecke und zuletzt das Geschlecht 1. Die Auswahl der richtigen Korrektur bleibt beim Agenten. Eine autonome Entwurfs- und Reparaturschleife ist ein späteres Ziel.


## 5. Tokenmessungen

Gezählt wurde mit `tiktoken-rs 0.12.1` und `o200k_base` im Modus `ordinary`. Einsparung = `100 · (1 − Summe Theo / Summe Vergleich)`. Die Prozentwerte beziehen sich auf die tatsächlichen Summen. Die Gruppen werden getrennt gezeigt, damit ein einzelnes großes Asset oder viele sehr kleine Standardaufträge das Bild nicht verdecken.

### Skripte

Für die eigenständige Blender-Fassung zählen Import und Zurücksetzen der Szene mit. Export und Aufruf gehören erst zur Werkzeugmessung. Bob-Pipe wurde statisch gezählt. Seine Ausführung und Geometrie sind unbestätigt.

| Aufgaben | Theo | Bob-Pipe | Blender-Python | Theo gegenüber Blender |
| --- | ---: | ---: | ---: | ---: |
| 4 Grundformen | 4 | 31 | 103 | −96,12 % |
| 4 Formen mit Maßen | 27 | 41 | 137 | −80,29 % |
| 4 prozedurale Aufgaben | 16 | 89 | 248 | −93,55 % |
| 4 Baugruppen | 34 | 157 | 354 | −90,40 % |
| **16 Entwicklungsfälle** | **81** | **318** | **842** | **−90,38 %** |
| 4 Baugruppen mit neuen Parametern | 65 | 201 | 393 | −83,46 % |
| 4 weitere Zusammensetzungen | 83 | 138 | 255 | −67,45 % |
| **8 Zusatzfälle** | **148** | **339** | **648** | **−77,16 %** |
| **Handwagen** | **269** | **705** | **548** | **−50,91 %** |
| **Alle 25 Aufgaben** | **498** | **1.362** | **2.038** | **−75,56 %** |

Für die 25 reinen Modellierungsrümpfe ohne Blender-Initialisierung ergeben sich 498 gegenüber 1.663 Tokens, entsprechend 70,05 % Einsparung. Gegenüber den statischen Bob-Eingaben sind es 63,44 %. Ein Wettbewerb um die kürzeste mögliche Lösung fand nicht statt. Alternative Befehle und eigene wiederverwendbare Blender-Hilfsfunktionen können die Ergebnisse verändern.

**Wo die Einsparung entsteht.** Der erste Aufgabensatz hat die Auswahl der nativen Generatoren beeinflusst. Ohne diese Generatoren benötigt er 142 statt 81 Tokens. Die acht Zusatzfälle wurden danach festgelegt. Hier sinkt der Bedarf von 226 auf 148. Keiner dieser Sätze ist ein verdeckter Test durch unabhängige Dritte.

**Praxisfall Handwagen.** Das kommentierte Programm mit sprechenden Namen benötigt einschließlich Zeilenumbruch 569 Tokens. Eine gekürzte Vorfassung mit Vorlagen und Reihen kam auf 482. Spiegelkopien, Millimeter und verkettete Muster senkten diesen Wert um 44,19 % auf 269 Tokens ohne abschließendes LF. Die entsprechende Datei hat mit LF 270 Tokens. Dieser Fall beeinflusste die Erweiterung der Sprache. Die Kurzfassung verwendet automatisch erzeugte Namen. Wer Teilnamen als Schnittstelle benötigt, muss sie erhalten und mitzählen. Die Dreieckszahl blieb unverändert. Der größte beidseitig abgetastete Abstand zur beschriebenen Theo-Ausgangsgeometrie lag unter `5,2·10⁻¹⁶` m.

### Werkzeugkosten und Fehlerkorrektur

Die Kontrollaufgabe fügt einmal ein ungültiges `?` am Skriptende an. Für separate CLI-Aufrufe werden JSON-Argumente, die gemeinsame Aufgabe und für alle dieselben knappen Erfolgs- und Fehlermeldungen gezählt. Beim Fehler wird das korrekte Programm erneut übertragen. Im Vergleich mit vorinstallierten Hilfen bekommen alle drei Systeme denselben gedachten Adapter mit kurzem stdin-Aufruf und wörtlicher Ersetzung. Der Sitzungsversuch misst die tatsächlichen Theo-Antworten samt Korrektur `^?=>`, einer festgelegten JSON-Hülle und einem Start je Aufgabensatz.

| Kontrollierter Verlauf über 25 Aufgaben | Theo | Bob-Pipe | Blender | Theo gegenüber Blender |
| --- | ---: | ---: | ---: | ---: |
| Getrennte CLI-Aufrufe, erster Versuch | 1.647 | 2.728 | 3.791 | −56,55 % |
| Getrennte CLI-Aufrufe, je ein Fehler | 2.770 | 4.933 | 7.041 | −60,66 % |
| Geteilte Hilfen für alle, erster Versuch | 1.397 | 2.291 | 2.655 | −47,38 % |
| Geteilte Hilfen für alle, je ein Fehler | 1.872 | 2.754 | 3.116 | −39,92 % |
| Theo-Sitzungen gegenüber einzelnen Blender-Aufrufen | 1.352 | – | 3.791 | −64,34 % |
| Theo-Sitzungen mit je einer Korrektur gegenüber einzelnen Blender-Aufrufen | 2.042 | – | 7.041 | −71,00 % |

**Das Ziel von 70–90 % über den gesamten Agentenablauf ist damit nicht belegt.** Ein kontrollierter Verlauf mit unterschiedlichen Betriebsarten liegt im Zielbereich. Bei gleichen Annahmen bleiben die Werkzeugkosten unterhalb der angestrebten Einsparung. Freie Agentenentscheidungen, System- und Tooltexte, Referenzabrufe, Bildanalyse und interne Verarbeitung sind hier nicht vollständig erfasst. Gerade beim Handwagen setzt die Aufgabe eine bereits vorliegende Maßreferenz voraus.

Alle 25 gezielt beschädigten Theo-Programme lieferten den erwarteten Fehler und hielten die letzte gültige Datei intakt. Nach der Korrektur waren alle 25 GLBs bytegleich mit den gültigen Einzelaufrufen. Das misst einen reproduzierbaren Fehlerfall. Eine allgemeine Quote selbstständiger KI-Korrekturen lässt sich daraus nicht ableiten.

### Abrufe auf das Nötige begrenzen

`theo spec b` benötigt 12 Tokens, `theo spec wheel` 35, `theo spec ops` 102 und die ganze Referenz 451. Der getrennte Skill-Einstieg braucht 348 Tokens. Die beiden Detailreferenzen kosten weitere 2.227 und 2.392 Tokens nur beim Laden. Bei einzelnen einfachen Aufträgen kann schon das Laden der Hilfe den Skriptvorteil aufbrauchen.

Für den Abruf des **Volumens eines bekannten Teils** fielen im ersten Satz 254 statt 3.714 Tokens an. Beim Handwagen brauchte die gezielte Frage 19 statt 8.974 Tokens für eine vollständige Statistik aller Teile. Beide Wege lieferten denselben Wert. Diese Zahlen betreffen allein die Abfrage und ihre Antwort.

Die Rohdaten stehen für die [16 Fälle](benchmarks/tokens.json), [acht Zusatzfälle](benchmarks/variant-tokens.json), den [Handwagen](benchmarks/wagon-tokens.json), die drei Sitzungen [A](benchmarks/session.json), [B](benchmarks/variant-session.json) und [C](benchmarks/wagon-session.json) sowie die [Hilfekosten](benchmarks/context.json) bereit. Das [Messprotokoll](docs/benchmarks.md) legt die gezählten Nachrichten offen.


## 6. Tests und Geometriequalität

| Prüfung | Ergebnis |
| --- | --- |
| Geometrie einschließlich ausführbarem Dokumentationsbeispiel | 37/37 |
| Exportbibliothek und unabhängiges Lesen der Formate | 8/8 |
| CLI, Parser, Sitzungen, Beispieldateien und Skill | 29/29 |
| **Rust-Workspace** | **74/74** je geprüftem Build, keine ignorierten Tests |
| Getrenntes Messwerkzeug einschließlich Prüfung der archivierten Belege | 10/10 |
| deterministische Eingabeprüfung | 9.600 kurze Texte ohne Parserabsturz |
| beschleunigte Kontakttests | 12.000 nicht entartete Dreieckspaare gegen die vollständigen Kantentests |
| JSON und Kurzsprache | Für die acht Grundformen bytegleiche Ergebnisse in allen vier Formaten |
| Kurzbefehle und explizite Standardparameter | 12/12 bytegleiche GLBs einschließlich Baugruppen |
| Khronos glTF Validator 2.0.0-dev.3.10 | 62 reguläre Dateien plus eine GLB am Dreieckslimit, null Fehler und null Warnungen |

**Umgebungen.** Die Engine-Tests liefen unter Linux x86-64 mit Rust 1.100.1 und 1.85.0, jeweils in Debug und Release. Beide Release-Builds erzeugten aus der kommentierten Eingabe eine bytegleiche Handwagen-GLB. Formatprüfung, Clippy mit Warnungen als Fehlern und Rustdoc ohne Warnungen bestanden. `cargo check --workspace --all-targets` bestand für Windows x64 GNU und macOS ARM64. Es gab keine native Ausführung auf diesen beiden Betriebssystemen. Eine lokale [CI-Konfiguration](.github/workflows/ci.yml) bildet die Plattformmatrix ab. Eine externe CI-Ausführung ist nicht erfolgt.

**Abdeckung.** Enthalten sind analytische Flächen und Volumina polygonaler Körper, Konvergenz bei steigender Auflösung, Transformationen über verschiedene Größenordnungen, Punktkontakte und Selbstüberschneidungen, geringe Abstände, negative Skalierungen, Grenzwerte von Indizes und Dateilängen, f32-Präzisionsverlust und intakte Ziele nach Fehlern. Unter anderem wurden zwei stille Eingabeprobleme korrigiert. Benannte JSON-Objekte dürfen nicht durch Positionslisten ersetzt werden. Nichtnull-Literale, die beim Einlesen auf null unterlaufen, werden abgewiesen.

### Vergleich mit Blender

| Satz | Akzeptiert | Einzelteile | Größter abgetasteter Oberflächenabstand | Größte relative Volumenabweichung |
| --- | ---: | ---: | ---: | ---: |
| [Entwicklung](benchmarks/quality.json) | 16/16 | 49 | 1,258 µm | 0,0000835 % |
| [Neue Varianten](benchmarks/variant-quality.json) | 8/8 | 33 | 0,112 µm | 0,0000940 % |
| [Handwagen](benchmarks/wagon-quality.json) | 1/1 | 106 | 0,085 µm | 0,000414 % |
| Grenzwert pro Teil | | | 10 µm | 0,001 % |

Die größte Abweichung einer Begrenzungsboxecke liegt bei 1,157 µm und die größte relative Flächenabweichung bei 0,000220 %. Die jeweiligen Grenzen sind 10 µm und 0,001 %. Alle akzeptierten Teile haben gleiche Zuordnung, geschlossene Einzelhüllen, positive Orientierung und gleiches Geschlecht. Der Vergleich nutzt exportiertes Theo-OBJ und die von Blender ausgewerteten Netze.

Dreiecksanzahlen können bei gleicher Oberfläche abweichen. Am Handwagen zerlegt Theo die Flächen in 7.524 Dreiecke und Blender in 7.436. Der Oberflächenvergleich misst in beiden Richtungen alle Vertices und Dreiecksschwerpunkte gegen die nächste Dreiecksfläche. Das Ergebnis ist eine Stichprobe. Es garantiert weder den größten Abstand an jedem Punkt noch eine fehlerfreie Fertigungspassung. Die topologische Prüfung beider Seiten nutzt den Theo-Kern.

### Grenztest und Regressionen

- `s1 1000 501` erzeugte 500.002 Vertices und **1.000.000 Dreiecke**. Die GLB umfasst 18.000.704 Byte. Der [externe Prüfbericht](benchmarks/million.json) bestätigt beide Anzahlen und meldet weder Fehler noch Warnungen.
- `s1 1000 502` würde 1.002.000 Dreiecke erzeugen. Das Programm meldete `limit` und ließ die zuvor erfolgreiche Datei bytegleich bestehen.
- Die übrigen [62 Formatprüfungen](benchmarks/khronos.json) umfassen je GLB und glTF für 24 Aufgaben, sechs Dateibeispiele und eine zusätzliche Kugel mit 65.794 Vertices für den Wechsel zu 32-Bit-Indizes.
- Die Korrektursitzung prüft auch nicht eindeutige Ersetzungen, ungültiges UTF-8 und überlange Anfragen. Es gibt keine automatische Änderung des Modells, wenn der Agent die Absicht nicht eindeutig ausdrückt.

## 7. Laufzeit, Speicher und Wiederholbarkeit

**Messumgebung.** Debian 13, Linux 6.18.64 x86-64, AMD EPYC 7763, CPU-Quote von vier Kernen, 16 GiB Speicherlimit. Die Messreihen wurden seriell an den logischen Kern 2 gebunden. Blender lief im Hintergrund mit Werkseinstellungen und einem Thread. Die [Umgebungsdaten](benchmarks/environment.json) enthalten Versionen, Optionen und SHA-256-Prüfsummen. Der optimierte Theo-Build misst **1.366.992 Byte**. Die dynamischen Abhängigkeiten beschränken sich hier auf Systembibliotheken.

### Vergleich ganzer Programme

Ein Warmlauf pro Aufgabe und Programm wurde verworfen. Es folgten 21 Läufe je Kombination mit wechselnder Startreihenfolge. Zeit ist die Wanduhr vom Start des Kindes bis zum Prozessende einschließlich Szeneneinrichtung, Modellierung und GLB-Ausgabe. Theo führt seine automatische Prüfung durch. Die Dateiprüfung und das Wiedereinlesen liegen außerhalb der Zeitmessung. Speicher ist der Median der Spitzenwerte je Kindprozess.

| Modell | Theo Median | Theo p95 | Blender Median | Blender p95 | Theo RSS | Blender RSS |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Würfel | 1,240 ms | 1,673 ms | 1.974,932 ms | 2.130,373 ms | 1,90 MiB | 242,94 MiB |
| Versetzte Kugel | 3,576 ms | 4,186 ms | 1.938,596 ms | 2.150,672 ms | 2,03 MiB | 235,95 MiB |
| Rohr | 2,218 ms | 2,860 ms | 1.903,128 ms | 2.106,017 ms | 1,88 MiB | 243,20 MiB |
| Speichenrad | 3,026 ms | 3,476 ms | 1.848,315 ms | 2.033,094 ms | 2,02 MiB | 235,59 MiB |
| Handwagen, Kurzfassung | 27,639 ms | 29,315 ms | 2.194,364 ms | 2.376,850 ms | 3,51 MiB | 252,43 MiB |

Die Zeiten sind für einzelne Headless-Aufträge relevant. Gerade bei kleinen Modellen fällt Blenders Initialisierung stark ins Gewicht. Ein dauerhaft laufender Blender-Prozess hätte andere Kosten. Die Messung erlaubt weder eine Aussage über das Verhältnis der reinen Geometriekerne noch einen direkten Vergleich mit Bob.

**Reproduzierbarkeit.** In den [vier Grundvergleichen](benchmarks/paired.json) und der [Handwagenreihe](benchmarks/wagon-paired.json) stimmten alle 105 gemessenen Theo-Dateien mit ihrem jeweiligen Warmlauf byteweise überein. Bei Blender waren es 84 von 105. Die versetzte Kugel ergab einschließlich des Warmlaufs 14 unterschiedliche Dateien. Alle 18 unterschiedlichen Dateipaare der fünf Vergleichsfälle bestanden den erneuten Import und Geometrievergleich. Andere Bytes sind hier kein Nachweis schlechterer Geometrie.

In der [gesonderten Theo-Reihe](benchmarks/process.json) stimmten auch alle 336 Dateien über 16 Aufgaben mit dem jeweiligen Warmlauf überein. Die Mediane lagen zwischen 1,053 und 4,022 ms. Der Tisch hatte einen Median von 2,701 ms, ein p95 von 18,451 ms und einen Höchstwert von 24,187 ms. Die beiden langsamen Messungen blieben erhalten. Der Median der RSS-Spitzen lag je Fall zwischen 1,89 und 2,03 MiB. Eine Bitgleichheit über verschiedene Plattformen, Compiler und Betriebssysteme wird nicht zugesichert.

**Korrektur am Speicherexperiment.** Ein früher Versuch lieferte für alle kleinen Programme exakt 2.383.872 Byte. Eine Gegenprobe zeigte den Einfluss des größeren Elternprozesses. Die endgültige Reihe nutzt einen eigenen kleinen Rust-Messprozess und `wait4`. Die Zeit des Messprogramms selbst wird ausgeklammert. RSS umfasst unter anderem gemeinsam genutzte Seiten und ist kein exakter Heap-Wert.

### Kernmessung im Speicher

Median aus 31 Chargen nach drei Warmchargen, jeweils je Operation einschließlich Freigabe. Die Spalten messen eigenständige Arbeitsvorgänge. Die GLB-Spalte enthält eine f32-Nachprüfung, falls sich beim Runden Werte ändern.

| Form | Dreiecke | Erzeugen | Kopie und Transformation | Prüfung | GLB im Speicher |
| --- | ---: | ---: | ---: | ---: | ---: |
| Quader | 12 | 0,043 µs | 0,130 µs | 6,673 µs | 7,254 µs |
| Zylinder, 64 Segmente | 256 | 1,300 µs | 0,648 µs | 387,902 µs | 410,675 µs |
| UV-Kugel, 32 × 16 | 960 | 2,204 µs | 2,226 µs | 1.088,789 µs | 891,048 µs |
| Torus, 64 × 24 | 3.072 | 5,100 µs | 7,163 µs | 3.632,865 µs | 3.436,386 µs |
| Ikosaederkugel, Stufe 4 | 5.120 | 332,223 µs | 11,805 µs | 4.979,877 µs | 5.412,717 µs |

Die [Kernmessung](benchmarks/kernel.json) zeigt, dass bei den Drehkörpern vor allem die Geometrieprüfung Zeit kostet. Dreiecke am Zentrum einer Zylinderdeckfläche erzeugten besonders viele Kandidaten. Ein früher Test auf strikte Trennung verwirft eindeutig getrennte Paare, ohne eine Abstandstoleranz einzuführen. Im [Vorher](benchmarks/kernel-before.json)-[Nachher](benchmarks/kernel-after.json)-Versuch fiel der Median der Zylinderprüfung von 2,866 auf 0,400 ms. Die Ikosaederkugel wurde in dieser Reihe von 5,116 auf 5,335 ms etwas langsamer. Eine pauschale Beschleunigung aller Formen ist daraus nicht abzuleiten.

## 8. Was als Nächstes folgt

Der [Entwicklungsplan](docs/roadmap.md) beschreibt Abnahmekriterien, Reihenfolge und Abhängigkeiten. Die kurze Syntax und die Sitzung wurden für frühe Tokenmessungen vorgezogen. Der Umfang dieser Lieferung ist der erste Geometrie- und Exportstand.

| Version | Ziel | Entscheidende Prüfung |
| --- | --- | --- |
| 0.2 | Editierbare Topologie, Extrusion, Union, Difference, Intersection, Bevel, Solidify, Subdivision und explizite Reparatur | Berührungen, koplanare Fälle, dünne Wände, Volumenidentitäten, Herkunft geänderter Elemente |
| 0.3 | Erweiterung der kurzen Befehle zu einer typisierten DSL mit Quellspannen, Parametern, Instanzen und begrenzter Auswertung | Bestehende Befehle erhalten, mehrdeutige Programme abweisen, Kosten auf neuen Aufgaben messen |
| 0.4 | Attribute, Materialien, prozedurale Texturen, Licht, Kamera und reproduzierbare eigene Vorschau | Referenzbilder, Tiefen- und Normalenbilder, feste Seeds, später Pathtracing und GPU nach Messung |
| 0.5 | Agentenkreislauf mit gezielter Korrektur, Ansichten und optionalem MCP-Adapter | Erstversuch, Erfolg unter Budget, reale Werkzeugkosten, keine Verschlechterung still akzeptieren |
| 0.6+ | LOD, UV-Unwrapping, Kollision, Optimierung, Landschaften, Vegetation und modulare Assets | Geometrieabstand, Nähte, Speicher, Zielhardware und Wiederholbarkeit |

**Priorität für den nächsten Messzyklus.** Der Handwagen zeigt die Grenze reiner Syntaxverkürzung bei vielen unabhängigen Maßen. Weitere Einsparungen sollten aus wiederverwendbaren, parametrisierbaren Bauteilen und kurzen Änderungen an bestehenden Modellen kommen. Dafür zunächst neue Aufgaben und Referenzmaße festlegen, dann Generatoren entwickeln. Versteckte Hilfsprogramme, verlorene Maße, weniger Segmente oder schlechtere Erfolgsraten dürfen die Zielwerte nicht künstlich verbessern.

## 9. Ergebnisse selbst nachprüfen

Der geprüfte Implementierungsstand im lokalen Git-Verlauf ist `f45baa0b538cbf9d3183dde16a379fe487aa2ec9`. Das Quellarchiv enthält zusätzlich diesen Bericht. Es gab keinen Push und keine externe Veröffentlichung. Build und Standardtests nutzen das Haupt-Lockfile. Für die Vergleichsmessungen existiert ein zweites Lockfile.

```sh
cargo test --workspace --locked
cargo test --workspace --release --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo bench --bench kernel --locked
cargo test --manifest-path tools/measure/Cargo.toml --release --locked
cargo build --manifest-path tools/measure/Cargo.toml --bins --release --locked
tools/measure/target/release/theo-measure tokens
tools/measure/target/release/theo-measure tokens --variants
tools/measure/target/release/theo-measure tokens --wagon
```

Die genaue Messanleitung einschließlich optionaler Programme, Kernbindung, GLB-Reimport und Kontrollansicht steht in [docs/benchmarks.md](docs/benchmarks.md). Die Rohwerte sind in [benchmarks](benchmarks) abgelegt. Das optionale Rust-Messprojekt benötigt Rust ab 1.95. Die Programme für die drei Systeme stehen in [cases.json](tools/measure/cases.json), [variants.json](tools/measure/variants.json) und [wagon.json](tools/measure/wagon.json).

| Datei | SHA-256 |
| --- | --- |
| `theo` im Linux-Paket | `5b63d782ed5e49300dcdc989adc12d3531e9115e19c264a65bc70bad1aea62d5` |
| `Theo-0.1.0-linux-x86_64.tar.gz` | `38dd1616e487020cc36623498f4eb099406455ae863a5e579672ac0177b713c1` |
| `Theo-Handwagen.glb` aus der kommentierten Fassung | `48a9f41fb0b0ca08f9e6e5aab578ffbd86ad6380fb80e8cced6f8eaaafd0318c` |
| `Theo-Handwagen.zip` mit beiden Eingaben, vier Exporten und Ansicht | `16f0066eab86c27c0772e29aec8edeac4f19d91803725d4352395e6dbe73eeaf` |

Der aus dem Quellarchiv neu aufgebaute Linux-Build stimmte byteweise mit der ausführbaren Datei im Linux-Paket überein. Alle vier Handwagenexporte waren ebenfalls bytegleich. Die Prüfung dieses Neuaufbaus verwendete einen eigenen Build-Ordner und den lokalen Cargo-Paketcache. Das Quellarchiv enthält die Lockfiles. Beim ersten Build ohne vorhandenen Paketcache benötigt Cargo Zugriff auf die Paketquellen.

**Offene Nachweise.** Die native Ausführung auf Windows und macOS, der direkte Bob-Lauf, eine eigene Veröffentlichungslizenz, eine rechtliche Namensprüfung und eine vollständige Messung echter KI-Agentensitzungen stehen aus. Die Kontrollansicht zeigt die exportierte Geometrie. Eigene Bildausgabe, Boolesche Operationen und automatische Mesh-Reparatur gehören zu den nächsten Entwicklungsstufen.
