# Eigene TheoScript-Modelle sammeln und austauschen

**Theo3D ab 1.3.5** · [Beispiele](../examples/library) · [Patch Notes](patchnotes-1.3.5.md) · [Abgleich zweier PCs](abgleich.md)

Einmal entwerfen, in mehreren Gebieten einsetzen. Ein Agent kann neue Bauteile aus einer geprüften Szene übernehmen. Beim nächsten Auftrag sucht er nach passenden Modellen und gibt nur Namen, Abweichungen und Platzierungen an. Aus den gespeicherten Bauanweisungen erzeugt Theo wieder die Geometrie und die Materialien. Der erste Entwurf und die künstlerische Beurteilung bleiben Arbeit für den Menschen und seinen Agenten.

Eine `.thlib` ist eine Textdatei mit Bauanweisungen. Ihr könnt verschiedene Konzeptbilder verwenden, unabhängig sammeln und einzelne Modelle austauschen. Jeder arbeitet mit seiner lokalen Kopie. Es gibt keinen automatischen Upload, kein zentrales Konto und keine Synchronisation. Zum Arbeiten genügt eine ausdrücklich ausgewählte Datei. Die für Godot erzeugte `library.glb` ist dagegen ein fertiges 3D-Asset.

## In fünf Minuten ausprobieren

Entpacke den Quellstand in einen eigenen Ordner und öffne dort das Terminal. Du brauchst Python ab 3.10, Rust mit Cargo ab 1.85 und einen passenden Linker. Beim ersten Start holt Cargo bei Bedarf die in `Cargo.lock` festgelegten Abhängigkeiten und baut Theo. Der erstmalige Build kann länger dauern. Auf manchen Systemen heißt der Python-Befehl `python3`. Verwende für jede Ausgabe einen neuen Namen.

```sh
python tools/theo.py doctor -o Abgleich01 --against docs/1.4.3/doctor.json
python tools/theo.py info --check
python tools/theo.py library check examples/library/sun.thlib
python tools/theo.py library list examples/library/sun.thlib --find bea --details
python tools/theo.py script examples/library/terrace.ths --library sun=examples/library/sun.thlib -o Terrasse01 --review --brief --focus Dial --device auto
```

Beide Rechner sollten dieselbe `source_id` und jeweils `check.library = true` und `check.brief = true` melden. Die Versionsnummer allein reicht dafür nicht aus. Die Referenz in diesem Paket wurde mit `847851b9a40ed1f2` erzeugt. Wenn bei `doctor` das Feld `path_binary_differs` gesetzt ist, verwende weiter den Projektstarter oder den Pfad aus `python tools/theo.py path`. Ein global installiertes Theo kann älter sein.

[Die Terrasse](../examples/library/terrace.ths) hat vier Modelltypen, zwölf Instanzen und 39.428 Dreiecke. Öffne `Terrasse01/world.png` und `Terrasse01/angle.png`. Achte auf die zwei unterschiedlich hohen und gefärbten Leuchtenreihen und die Ringe der Armillarsphäre.

![Zwei Reihen verschieden hoher Leuchten um eine Armillarsphäre bei Dämmerung](1.3.5/terrace.png)

## Gezielt ein Modell verwenden

Die Suche liefert standardmäßig bis zu 32 Namen. `--find` sucht einen Teil des Namens unabhängig von der Großschreibung. `--details` nennt Farbkanäle, Varianten und die Vorgaben numerischer Parameter. `--offset 32 --limit 8` holt eine weitere Seite. Der Agent braucht dafür weder die komplette Bibliothek noch den Geometrieexport im Chat.

Das folgende Beispiel ist eine vollständige Szene. Speichere sie als `Hof.ths`.

```text
world Hof seed=346
use sun:Beacon as=Lampe p.height=2 color.Enamel=397c89
row Lampe 5 -4,0,0 2,0,0
```

```sh
python tools/theo.py script Hof.ths --library sun=examples/library/sun.thlib --check
```

`sun` ist der Name, unter dem du die Datei in diesem Aufruf bereitstellst. `Beacon` ist die gespeicherte Leuchte, `Lampe` ihr lokaler Name. Für ein Einzelstück reicht `use sun:Beacon at=0,0,0`. Bei mehreren Kopien lohnt sich eine gemeinsame Definition und eine Anweisung wie `row`. Für zwei verschiedene Formen oder Farben nutze zwei `use`-Zeilen mit unterschiedlichen lokalen Namen. Gib beim Prüfen, Rendern und Exportieren dieselben Bibliotheken mit.

- `param height 1.65` vor den Formzeilen eines `model` legt einen Zahlenwert fest. `$height` kann als ganzer Zahlenwert oder als Vektorkomponente stehen, etwa in `tube Enamel 0,0,0,.14 0,0,$height,.08`. `p.height=2` ändert diesen Wert an allen vorgesehenen Stellen. Keine Ausdrücke oder Dateipfade. Rohe `part`-JSON-Daten bleiben unverändert.
- `color.Enamel=397c89` ersetzt die Grundfarbe des lokalen Materials. Verwende sechs Hexziffern ohne Raute. Die anderen Materialeigenschaften bleiben erhalten. Ein gleichnamiges Material im Nachbarmodell wird separat behandelt.
- Zentimeter und Meter dürfen gemischt werden. Ein Modell aus einer Szene mit `unit cm` merkt sich das in seiner Kopfzeile (`model Pfosten unit=cm`) und behält überall seine Größe. `at`, `spacing` und Maße in der `use`-Zeile richten sich nach der Szene. Werte mit `p.` richten sich nach dem gespeicherten Modell. `library list --details` zeigt dafür `"unit":"cm"`. Ältere Theo-Fassungen lehnen solche Einträge mit einer Meldung ab.
- `as`, `at`, `yaw` und `scale` bestimmen Name und Aufstellung. Der gespeicherte Seed gilt auch beim Umbenennen. Verwende einen neuen `seed` nur, wenn du eine andere Variante willst.
- Eine eingebundene Sammlung wird beim Start von `script -i` eingelesen. Starte für eine andere Fassung eine neue Sitzung. Mit `--unpack` kannst du ein eingebundenes Gebiet als vollständiges, editierbares TheoScript ausgeben. Ein vollständiger Export mit Bibliothek enthält ebenfalls eine eigenständige `source.ths`.

## Eine Sammlung aufbauen und erweitern

Das [Werkstattbeispiel](../examples/library/workbench.ths) enthält die Leuchte, die Armillarsphäre und einen Boden. Erstelle zuerst eine Sammlung mit nur der Leuchte. Übernimm dann die Armillarsphäre in eine neue Fassung. So entsteht die mitgelieferte [Beispielbibliothek](../examples/library/sun.thlib).

```sh
python tools/theo.py library save examples/library/workbench.ths --only Beacon -o Meine01.thlib
python tools/theo.py library save examples/library/workbench.ths --base Meine01.thlib --only Meridian -o Meine02.thlib
python tools/theo.py library check Meine02.thlib
python tools/theo.py library list Meine02.thlib --details
```

`save` prüft zuerst die ganze Szene und dann die losgelösten Modelle mit ihren Vorgaben. Es erfasst `model` und `asset` einschließlich Varianten, Seed und der benötigten Materialien. Eingebaute Vorlagen werden zuerst aufgelöst. Die Modelle müssen in einer gültigen Szene stehen. Figuren aus Anima (`actor`, `walk`, `cast`, `duel`) bleiben in der Szene, ihre Dateien werden dafür nicht gebraucht. Ein loses GLB, beliebige `program`- oder `proto`-Anweisungen und ganze Kamerafahrten werden nicht in Modellrezepte umgewandelt.

`--base` behält alle Einträge der alten Fassung und stellt sie gleichzeitig für `use` bereit. Ohne `--only` oder `--replace` werden in diesem Fall bereits per `use` eingebundene Modelle übersprungen. Für eine Szene mit weiteren Sammlungen ergänze `--library name=DATEI.thlib`. Neue Namen kommen hinzu. Bei unterschiedlichen Definitionen desselben Namens bricht Theo ab. Für ein gezieltes Update nutze `--base ALT.thlib --replace --only Name -o NEU.thlib`. Die alte Datei bleibt immer erhalten.

Bewahre private Sammlungen außerhalb des Quellordners oder unter `out/` auf. Lege neue Fassungen in einem vorhandenen Verzeichnis an. Die Ausgabe muss frei sein. Verwende `--only` auch dann, wenn du nur einen freigegebenen Teil eines Entwurfs übernehmen möchtest.

## Nur ausgewählte Modelle teilen

`--base` behält die frühere Sammlung vollständig. Für eine kleine Datei zum Weitergeben wählst du deshalb per `merge --only` ausschließlich die gewünschten Einträge aus.

```sh
python tools/theo.py library merge Meine02.thlib --only Beacon -o ZumTeilen.thlib
python tools/theo.py library list ZumTeilen.thlib --details
python tools/theo.py library check ZumTeilen.thlib
```

Die Liste muss hier genau `Beacon` enthalten. Für die Weitergabe genügt `ZumTeilen.thlib`. Prüfe den Klartext vor dem Versenden. Enthalten sind Modellnamen, Bauanweisungen, Materialdaten und Parameter. Die ursprüngliche Kamera, Aufstellung, Kommentare und das Konzeptbild sind für die Sammlung nicht nötig. Handgeschriebene Dateien können eigene Kommentare enthalten. Teile nur Inhalte, die du weitergeben möchtest.

Beim Empfänger prüft `library check` alle Einträge mit ihren Vorgaben. Falls ihr beide `Beacon` habt, könnt ihr eure Dateien getrennt halten und `--library eigen=Meine02.thlib --library gast=ZumTeilen.thlib` verwenden. Dann sind `use eigen:Beacon as=West` und `use gast:Beacon as=Ost` eindeutig. So legt ihr auf Wunsch eine gemeinsame Datei mit festen Vorsilben an.

```sh
python tools/theo.py library merge eigen=Meine02.thlib gast=ZumTeilen.thlib -o Gemeinsam.thlib
python tools/theo.py library list Gemeinsam.thlib
```

Die Namen sind `eigen_Beacon`, `eigen_Meridian` und `gast_Beacon`. Unveränderte identische Definitionen können ohne Vorsilbe zusammenfallen. Bei einer Namenskollision überschreibt Theo nichts.

## Ein ganzes Gebiet nachbauen

```sh
python tools/theo.py library split examples/library/workbench.ths -o Getrennt01
python tools/theo.py script Getrennt01/scene.ths --library Getrennt01/models.thlib -o Probe01 --review --brief --focus Meridian
python tools/theo.py review Probe01
```

`split` liest die erzeugte Bibliothek wieder ein und vergleicht die Welt und die Studioeinstellungen mit dem Original. `verified=true` bestätigt diese Prüfung. Für den Nachbau braucht der Empfänger **beide** Dateien. Die verkürzte `scene.ths` enthält den Aufbau, die Kamera und das Licht. Bei reiner Modellweitergabe reicht die geprüfte Bibliothek oder ein daraus gewählter Ausschnitt.

`source_bytes` und `scene_bytes` vergleichen die Länge der beiden Szenendateien ohne die separate Bibliothek. `smaller` ist ein Bytevergleich. Sehr kurze Kataloganweisungen wie beim [Glockenhof](../examples/script/court.ths) bleiben oft günstiger. Nutze dort `split` nur, wenn du die Bauteile einzeln brauchst.

## Eigene Stile teilen

Eine Sammlung kann neben Modellen auch [eigene Stile](areas.md#your-own-style) enthalten. So bekommt jede Welt ihren Stil, und ihr tauscht ihn als Datei aus.

```sh
python tools/theo.py library save examples/styles/jade.ths --only Jade -o Stile01.thlib
python tools/theo.py library list examples/library/styles.thlib
python tools/theo.py library sheet examples/library/styles.thlib Retro -o Retro.png
python tools/theo.py script Welt.ths --library kit=examples/library/styles.thlib --check
```

In der Szene genügt `hall 14,24,9 style=kit:Retro`. Mit `use kit:Retro as=Nacht shade=.4` entsteht daraus ein eigener, abgewandelter Stil `Nacht`. Dort gelten alle Optionen der `style`-Zeile. `check`, `merge`, `--base`, `--replace` und `--only` behandeln Stile wie Modelle. `merge kit=...` nennt sie `kit-Retro`. `split` legt die Stile der Szene zu den Modellen, die Szene selbst braucht sie danach nicht mehr. `library list` ohne Datei zeigt die eingebauten Stile mit Vorgaben und Rollen.

Eine Datei mit Stilen beginnt mit `theolib 2`. Theo vor 1.4 lehnt sie mit `expected theolib 1` in Zeile 1 ab, und dort steht der Grund. Dateien ohne Stile bleiben bei `theolib 1` und sind weiter mit älteren Fassungen lesbar.

## Kurze Prüfberichte lesen

`--review --brief` erzeugt zusätzlich zu `world.png`, `angle.png` und `review.json` die Datei `review.short.json`. `python tools/theo.py review ORDNER` liefert dieselbe Kurzform auch aus einem vorhandenen vollständigen Bericht, ohne erneut zu rendern. Dateiname und Standardeingabe `-` funktionieren ebenfalls. Für mehrere Szenen unterstützt `batch --mode review` sowohl `--brief` als auch wiederholtes `--library`.

| Feld | Bedeutung |
| --- | --- |
| `status`, `issues` | `attention` bei Hinweisen. `inspect` heißt, dass die Sichtprüfung noch aussteht. |
| `views`, `by_view` | Bildnamen in Reihenfolge und gegebenenfalls Hinweise pro Ansicht. |
| `triangles` | Dreiecke je Kopie der in einer Ansicht hervortretenden Modelle. Die Liste umfasst bis zu sechs pro Bild. |
| `coarse` | Betroffene grobe Modelle mit Dreiecken je Kopie, soweit der vollständige Bericht sie ausweist. Bei älteren Berichten kann das Feld fehlen. |
| `focus`, `focus_pct` | Gewähltes Motiv und sein sichtbarer Anteil in Prozent, erst Hauptbild, dann zweite Ansicht. |
| `renderer` | Genutztes Gerät, sofern im Bericht vermerkt. |

Bei einer Warnung prüfst du zuerst das genannte Modell in der betroffenen Ansicht. Vergleiche immer beide Bilder mit dem Konzept. Für einen Abgleich mit `compare`, die Fehlersuche oder den Godot-Test brauchst du weiterhin den vollständigen Bericht. Der kurze Bericht ändert weder die Auflösung noch die Geometrie.

## Messwerte

Windows x64, Theo 1.3.5, `source_id=d7c961804a602f75`, GPU-Prüfung mit Fokus auf das jeweilige Hauptmotiv. Gezählt wurden die UTF-8-Dateien mit `o200k_base` und `tiktoken-rs 0.12.1` im gewöhnlichen Textmodus. Die Sonnenwarte ist ein separater Testentwurf. Werkstatt und Glockenhof liegen im Paket.

| Testszene | Szene vorher | Szene mit vorhandener Bibliothek | Bibliothek separat | Bericht vollständig | Bericht kurz |
| --- | ---: | ---: | ---: | ---: | ---: |
| Werkstatt | 700 | 371 | 908 | 2.806 | 56 |
| Sonnenwarte, Entwurf | 833 | 276 | 1.299 | 3.062 | 98 |
| Sonnenwarte, ausgearbeitet | 1.235 | 287 | 1.853 | 3.022 | 73 |
| Glockenhof, eingebaute Vorlage | 54 | 1.587 | 12.209 | 3.061 | 107 |

Bei der ausgearbeiteten Sonnenwarte waren das 76,8 % weniger Szenentext und 97,6 % weniger Berichtstext. Die Bibliothek bleibt auf der Festplatte. Ihr erstmaliger Entwurf kostet Arbeit und Text. Suche, Befehle, Bilder, Rückfragen und gemeinsame Planung fehlen in dieser Zählung. Der Vergleich gilt für die beiden Berichtsdateien. Eine reine Erfolgsbestätigung an der Kommandozeile war auch zuvor kurz. Diese Messung sagt nichts über die gesamte Tokenabrechnung, die Renderzeit oder den Tokenizer eines anderen Anbieters aus.

Zum Nachmessen der Werkstatt nutze die drei Befehle unter „Ein ganzes Gebiet nachbauen“ mit `--device auto` an der Prüfanweisung. Zähle `examples/library/workbench.ths`, `Getrennt01/scene.ths`, `Getrennt01/models.thlib` und die beiden JSON-Berichte. Geräte- und Versionsangaben können die Zählung leicht verändern. Für die vier Fälle stimmten die acht geprüften Exportdateien vor und nach dem Austausch jeweils bytegenau überein.

## Format und Grenzen

Eine `.thlib` beginnt mit `theolib 1`, mit eigenen Stilen `theolib 2`. Die Datei enthält ausschließlich Definitionen von Modellen, Assets und Stilen, keine verschachtelten Importe. Bei Modellen sind Parameter und lokale Materialien vor der ersten Form erlaubt. Eine Szene kann nur auf explizit bereitgestellte Namen zugreifen. Halte pro Aufruf insgesamt höchstens 32 Bibliotheken mit zusammen 8 MiB und 1.024 unterschiedlichen Einträgen bereit. Pro Modell sind bis zu 32 Parameter und 16 Varianten möglich. Für die gebaute Szene gilt weiterhin die Obergrenze von 1.024 Prototypen einschließlich Varianten und aufgeteilter Modelle.

## Auftrag für Codex oder Claude

> Nutze die lokale Theo3D-Fassung aus diesem Ordner und lies AGENTS.md. Prüfe die Referenz sowie check.library und check.brief. Suche in den von mir freigegebenen Sammlungen gezielt nach passenden Modellen. Behalte die Silhouetten meines Konzepts bei und modelliere fehlende Teile selbst. Prüfe mit --review --brief und öffne beide PNGs. Übernimm nach meiner Freigabe die wiederverwendbaren Modelle in eine neue lokale Bibliotheksfassung. Wenn ich eine Auswahl zum Teilen möchte, erstelle mit library merge --only eine separate Datei und zeige ihren Inhalt als Namensliste. Sende nichts automatisch.
