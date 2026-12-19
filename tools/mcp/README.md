# Theo als lokales MCP-Werkzeug

Der optionale Adapter arbeitet synchron über Standardeingabe und Standardausgabe. Er benötigt Python ab 3.10 und die vertrauenswürdige lokale Theo-CLI. Der zugehörige Quellstand ist 1.1.0. Der eigenständig versionierte Adapter bleibt bei Protokollstand 1.0.0. Er installiert keine Pakete, öffnet keinen Port und trägt sich nirgends ein.

Zum Testen aus dem Stamm von Theo mit der selbst gebauten EXE

```powershell
python tools/measure/check_v05_mcp.py target/release/theo.exe
```

Ein Client startet `python -I -B` mit den weiteren Argumenten `ABSOLUTER_PFAD_ZU/theo_mcp.py`, `--theo` und dem absoluten Pfad zu `theo.exe`. Die Programme in versandten Anfragen bleiben Daten. Die EXE muss bereits lokal ausgewählt sein.

## Schnittstelle

Der Server unterstützt die [Initialisierung](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle), [stdio](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports) und [Werkzeuge](https://modelcontextprotocol.io/specification/2025-11-25/server/tools) von MCP 2025-11-25. Auf `initialize` folgt `notifications/initialized`. `ping` und `tools/list` dienen zur Prüfung. Es gibt genau ein Werkzeug `theo_correct`. Beispiel für `params` eines `tools/call`

```json
{"name":"theo_correct","arguments":{"job":{"v":1,"model":"v3;w=4mm;b(w)","edit":{"w":[1,20,1]},"goals":[{"metric":"size.x","target":0.012,"tol":1e-8}]},"trace":true}}
```

Der Auftrag enthält den Programmtext. `check` und `trace` sind optionale boolesche Schalter. In `content[0].text` steht die [Theo-Antwort](../../skills/theo/references/agent.md) einschließlich `source` als JSON. `isError` markiert Aufruffehler. Ein offenes Modell ist eine reguläre Diagnose, also auch `ok`, `valid` und `open` lesen.

Der Prozess akzeptiert nur Daten für `theo agent - --source` sowie die zwei Schalter. Keine Dateipfade für Modelle, Export, Ansichtsvorlagen, Prüfbelege oder Zwischenstände. Keine Shell. Jede Anfrage bekommt einen neuen Theo-Prozess. Eine kompakte Aufgabe darf höchstens 768 KiB haben, eine Transportzeile 5 MiB und 64 Verschachtelungsebenen. Das Zeitbudget ist auf 60 Sekunden beschränkt. Python beendet den lokalen Kindprozess nach 90 Sekunden, auch wenn ein einzelner Geometrieschritt länger liefe. Der Adapter bietet weder Benutzerverwaltung noch eine System-Sandbox, Streaming oder Abbruch laufender Arbeit per Nachricht. Bei Dateiausgaben oder längeren Aufträgen die CLI direkt verwenden.
