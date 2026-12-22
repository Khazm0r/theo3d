# Theo als lokales MCP-Werkzeug

### Lokale Modellbibliotheken

Mit `--areas AUSGABE --library sun=examples/library/sun.thlib` schaltest du eine [Sammlung](../../docs/library.md) für die Sitzung frei. Verwende für weitere Dateien jeweils ein eigenes `--library`. Gib nur Inhalte frei, die der Client durch Suchen und Exporte sehen darf. Halte die Dateien während der Sitzung unverändert. Der Client wählt keine Pfade. `theo_library_list` wird bei einer freigegebenen Bibliothek angeboten und liefert bis zu zwölf Treffer je Aufruf. Mit `offset` blätterst du weiter. Das Hilfewerkzeug kennt auch `library` und `review`.

```json
{"name":"theo_library_list","arguments":{"find":"bea","details":true}}
```

Ein Entwurf kann etwa `use sun:Beacon as=Lamp at=0,0,0` verwenden. Im Exportmodus `review` fügt `"brief":true` den Kurzbericht hinzu. `split` schreibt `models.thlib` und `scene.ths` in einen neuen Unterordner. Die Sammlung kann dabei alle verwendeten Bibliotheksmodelle enthalten. Einzelne Modelle für die Weitergabe per CLI auswählen.

Für [Gebiete](../../docs/areas.md) liefere dem Adapter die mit `python tools/theo.py path` ermittelte Version und prüfe das Thema `areas`. Bei einem geladenen Glockenhof kann der Agent zum Beispiel `{"name":"theo_script_export","arguments":{"revision":3,"mode":"review","focus":"ThLandmark"}}` mit der jeweils aktuellen Revision anfordern. Öffne beide Bilder und prüfe die Details. Für einen [Vergleich zweier Rechner](../../docs/abgleich.md) nutze die CLI.

Der optionale Adapter arbeitet synchron über Standardeingabe und Standardausgabe. Er benötigt Python ab 3.10 und die vertrauenswürdige lokale Theo-CLI. Der zugehörige Quellstand ist Theo 1.3.6. Der eigenständig versionierte Adapter bleibt bei Protokollstand 1.0.0. Er installiert keine Pakete, öffnet keinen Port und trägt sich nirgends ein.

Im [fertigen Download](https://github.com/Khazm0r/theo3d/releases/latest) liegt `theo.exe` im obersten Ordner. Setze sie dort statt `target/release/theo.exe` ein. Die Prüfprogramme unter `tools/measure` gibt es nur im Quellstand.

Zum Testen aus dem Stamm von Theo mit der selbst gebauten EXE

```powershell
python tools/measure/check_v05_mcp.py target/release/theo.exe
```

Ein Client startet `python -I -B` mit den weiteren Argumenten `ABSOLUTER_PFAD_ZU/theo_mcp.py`, `--theo` und dem absoluten Pfad zu `theo.exe`. Die Programme in versandten Anfragen bleiben Daten. Die EXE muss bereits lokal ausgewählt sein.

## Schnittstelle

Der Server unterstützt die [Initialisierung](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle), [stdio](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports) und [Werkzeuge](https://modelcontextprotocol.io/specification/2025-11-25/server/tools) von MCP 2025-11-25. Auf `initialize` folgt `notifications/initialized`. `ping` und `tools/list` dienen zur Prüfung. Ohne zusätzliche Schalter gibt es genau ein Werkzeug `theo_correct`. Beispiel für `params` eines `tools/call`

```json
{"name":"theo_correct","arguments":{"job":{"v":1,"model":"v3;w=4mm;b(w)","edit":{"w":[1,20,1]},"goals":[{"metric":"size.x","target":0.012,"tol":1e-8}]},"trace":true}}
```

Der Auftrag enthält den Programmtext. `check` und `trace` sind optionale boolesche Schalter. In `content[0].text` steht die [Theo-Antwort](../../skills/theo/references/agent.md) einschließlich `source` als JSON. `isError` markiert Aufruffehler. Ein offenes Modell ist eine reguläre Diagnose, also auch `ok`, `valid` und `open` lesen.

Dieses Werkzeug akzeptiert nur Daten für `theo agent - --source` sowie die zwei Schalter. Keine Dateipfade für Modelle, Export, Ansichtsvorlagen, Prüfbelege oder Zwischenstände. Keine Shell. Jede Anfrage bekommt einen neuen Theo-Prozess. Eine kompakte Aufgabe darf höchstens 768 KiB haben, eine Transportzeile 5 MiB und 64 Verschachtelungsebenen. Das Zeitbudget ist auf 60 Sekunden beschränkt. Python beendet den lokalen Kindprozess nach 90 Sekunden, auch wenn ein einzelner Geometrieschritt länger liefe. Der Adapter bietet weder Benutzerverwaltung noch eine System-Sandbox, Streaming oder Abbruch laufender Arbeit per Nachricht. Bei Dateiausgaben oder längeren Aufträgen die CLI direkt verwenden.

## Optionale TheoScript-Werkzeuge ab 1.3.5

Der Betreiber schaltet die Erweiterung beim Start des lokalen Clients ein. Mit `--script` erhält der Client Hilfe, eine Prüfung und Zugriff auf den Text seiner aktuellen Sitzung. `--areas` aktiviert diese Werkzeuge und erlaubt Exporte in einen vorher festgelegten vorhandenen Ordner. Wähle dafür einen eigenen Arbeitsordner. Die Programmeingabe bestimmt weder Pfade noch Schalter. Jeder Export erhält einen freien Unterordner. Die Antwort nennt seinen relativen Namen.

```powershell
python -I -B tools/mcp/theo_mcp.py --theo target/release/theo.exe --script
python -I -B tools/mcp/theo_mcp.py --theo target/release/theo.exe --areas C:/Theo/Ausgabe --preview-device cpu
```

Für ein bestehendes Gebiet kannst du `--start-area C:/Theo/Hof.ths` ergänzen. Das lädt die angegebene Datei einmal als Revision 1, aktiviert die Sitzung und prüft den Entwurf vor dem Start. Die Originaldatei bleibt unverändert. Mit `--areas` startet ein Export daneben in einem eigenen Unterordner. Gib nur eine Quelle frei, deren Inhalt der Client einschließlich der Kommentare lesen darf.

```jsonl
{"name":"theo_script_read","arguments":{"find":"model Bruecke","count":5}}
{"name":"theo_script_read","arguments":{"start":31,"count":3}}
```

`theo_script_read` liest die letzte geprüfte Revision. `start` beginnt bei 1. Mit `find` sucht Theo ab der angegebenen Zeile nach dem ersten wörtlichen Treffer. Die Antwort enthält `revision`, `start`, `end`, `total` und `text`. Ohne Angabe von `count` erhält der Client bis zu sechs Zeilen. Erlaubt sind 1 bis 32 Zeilen. Bei mehr als 16 KiB Text pro Ausschnitt fordere weniger Zeilen an.

Der Client startet genau einen der beiden Prozesse und spricht MCP über stdin/stdout. Als Ziel für Vorschauen sind `cpu`, `gpu` und `auto` möglich, voreingestellt ist die CPU. Die folgenden Zeilen zeigen aufeinanderfolgende `params` für `tools/call` nach der Initialisierung.

```jsonl
{"name":"theo_script_help","arguments":{"topic":"nature"}}
{"name":"theo_script","arguments":{"source":"world Allee seed=7\nasset Tanne pine height=5\nrow Tanne 8 0,0,0 3,0,0","draft":true}}
{"name":"theo_script","arguments":{"revision":1,"append":"move Tanne 2 .3,0,0"}}
{"name":"theo_script","arguments":{"revision":2,"replace":["height=5","height=6"]}}
{"name":"theo_script_export","arguments":{"revision":3,"mode":"godot"}}
```

* Die Hilfe kennt `script`, `nature` und `meshopt`. Die erste gültige Quelle hat Revision 1. Ein geänderter Text erhöht die Nummer. Eine Prüfung mit nur `revision` baut dieselbe Quelle vollständig. Eine neue `source` ersetzt die Sitzung nach erfolgreicher Prüfung. Das Feld `retained` meldet die erhaltene Revision nach einem Fehler.
* `mode` erlaubt `glb`, `meshopt`, `preview`, `review`, `godot`, `stage` und `split`. Jeder Export baut vollständig. `review` schreibt zwei Prüfbilder und `review.json`. Nur dabei ist `focus` für den Modellnamen zulässig. `godot` und `stage` schreiben jeweils `world.tscn`, `world.gd` und `library.glb`. `stage` fügt für die Sichtkontrolle Kamera, Beleuchtung und den Wassershader für die Flussvorlage hinzu. Bei einem Neustart geht der Text im Arbeitsspeicher verloren. Sichere die Quelle separat oder nutze einen der vollständigen Exporte.
* Höchstens 768 KiB pro Gebietstext und 90 Sekunden pro Prozess. Nutze für große Endbilder direkt die CLI. Es gibt keine automatische Veröffentlichung und kein automatisches Aufräumen abgeschlossener Exporte. Ein Timeout kann temporäre Dateien hinterlassen. Verwende nur vertrauenswürdige lokale Clients.
* Test der Erweiterung mit `python -I -B tools/measure/check_script_mcp.py target/release/theo.exe`. Eine kompakte Startanweisung steht in [Lokale KI](../../docs/lokal.md).
