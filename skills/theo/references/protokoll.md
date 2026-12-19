# Theo · Prozessvertrag und JSON v1

Der Prozess unterstützt zusätzlich [v3-Text und JSON-Pläne](v3.md). `--plan` ist ein eigener Modus für die statische Prüfung und Migration. Er ist mit `-o`, `-i`, `-s` und `-m` unvereinbar. Die folgenden JSON-Aufträge beschreiben das weiter unterstützte Schema v1.

## Ausführen

```text
theo [PROGRAMM | -f DATEI] [-o ZIEL] [-s | -m SCHLÜSSEL] [--max-tris N]
theo -i [-o ZIEL] [-s] [--max-tris N]
theo spec [THEMA ...]
theo --help
theo --version
```

`-f` entspricht `--file`, `-o` entspricht `--out`, `-s` entspricht `--stats`, `-i` entspricht `--stream` und `-m` entspricht `--metric`. Ohne Angabe der Quelle wird eine Pipe bis EOF gelesen. `-f -` erzwingt stdin auch am Terminal. Ein mit `{` oder `[` beginnender Auftrag wird als JSON gelesen. Ein gültiges Dokument ist immer ein Objekt. Sonst gilt die [Kurzsprache](sprache.md). Nur eine Eingabequelle pro Aufruf.

Ohne `-o` erfolgen Erzeugung und Prüfung in f64. Das Zielverzeichnis muss existieren. Die Endung entscheidet unabhängig von Groß- und Kleinschreibung. Eingabe und Ausgabe müssen verschiedene Dateien sein. Eine gültige neue Datei ersetzt ein bestehendes Ziel. Die CLI schreibt zunächst eine temporäre Datei im Zielverzeichnis. Bei Fehlern vor dem Ersetzen bleibt das alte Ziel unverändert.

## JSON v1

```json
{"v":1,"parts":[{"id":"steg","shape":{"box":[4,0.2,0.3]},"ops":[{"rotate":[0,0,30]},{"move":[1,0,0.15]}]},{"id":"pin","shape":{"cylinder":{"radius":0.1,"height":1,"segments":16}},"ops":[{"move":[0,0,1]}]}]}
```

`v`, `parts`, `id` und `shape` sind erforderlich. `ops` ist optional und standardmäßig leer. Unbekannte Felder, doppelte Schlüssel, fehlende Pflichtwerte und mehrdeutige Namen sind Fehler. Ein Objekt pro Teil mit eindeutiger ID. Pro Form genau einer der folgenden Einträge. Nur die in der rechten Spalte genannten Parameter dürfen fehlen.

| Inhalt von `shape` | Weglassbare Felder und Default |
| --- | --- |
| `{"box":[1,2,3]}` | keine |
| `{"cylinder":{"radius":1,"height":2,"segments":32}}` | segments 32 |
| `{"cone":{"radius":1,"height":2,"top":0,"segments":32}}` | top 0, segments 32 |
| `{"sphere":{"radius":1,"segments":32,"rings":16}}` | segments 32, rings 16 |
| `{"icosphere":{"radius":1,"level":2}}` | level 2 |
| `{"capsule":{"radius":1,"height":4,"segments":32,"rings":8}}` | segments 32, rings 8 |
| `{"pipe":{"outer":1,"inner":0.75,"height":2,"segments":32}}` | segments 32 |
| `{"torus":{"major":1,"minor":0.25,"segments":48,"rings":12}}` | segments 48, rings 12 |
| `{"mesh":{"vertices":[…],"triangles":[…]}}` | keine |

`ops` verarbeitet `{"move":[x,y,z]}`, `{"rotate":[x,y,z]}` und `{"scale":[x,y,z]}` in Listenreihenfolge. Alle drei Komponenten sind Zahlen. JSON verlangt führende Nullen vor dem Dezimalpunkt. Muster und Baugruppen sind in der Kurzform zugänglich. Für JSON die enthaltenen Einzelteile angeben.

Eigene Geometrie verwendet Vertex-Tripel in Metern und nullbasierte Dreiecksindizes. Die Reihenfolge ist von außen gegen den Uhrzeigersinn. Eine orientierte, geschlossene, zusammenhängende Hülle pro Teil. Standardmäßig gibt es keine Reparatur.

```json
{"v":1,"parts":[{"id":"tetra","shape":{"mesh":{"vertices":[[0,0,0],[1,0,0],[0,1,0],[0,0,1]],"triangles":[[0,2,1],[0,1,3],[0,3,2],[1,2,3]]}}}]}
```

### Reparatur und Bearbeitung

Nur unter `shape.mesh` ist die optionale Liste `"repair":["orient"]` erlaubt. Unbekannte oder doppelte Einträge werden abgelehnt. Jede Erlaubnis gilt ausschließlich für dieses Rohnetz. Die feste Reihenfolge ist unabhängig von der Liste.

| Eintrag | Freigegebener Eingriff |
| --- | --- |
| `weld` | Exakt gleiche benutzte Punkte verbinden. Kleinster benutzter Index bleibt. Kein Abstandsschwellwert. |
| `dedup` | Bei gleichen drei Indizes das erste Dreieck behalten. Die Wicklung kann unterschiedlich sein. |
| `unused` | Unbenutzte Punkte entfernen. Die relative Reihenfolge der übrigen bleibt erhalten. |
| `orient` | Wicklung je Fläche konsistent und danach global nach außen ausrichten. |

Ein erfolgreicher Auftrag mit Freigaben meldet standardmäßig zusätzlich `fix` mit der Anzahl geänderter Elemente. `-s` zeigt unter `parts[i].repair` die ursprünglichen Indizes. `weld` und `dedup` listen Paare `[entfernt,behalten]`, `unused` und `orient` die betroffenen Punkte bzw. Dreiecke. Leere Listen entfallen. `max_move` ist 0 m. `dv` ist die Änderung des eingeschlossenen Volumens in m³ vor weiteren Operationen oder `null` bei keinem verlässlichen Vergleich. Bei offenen oder nicht reparierbaren Hüllen scheitert der Auftrag. `theo -f examples/reparatur.json -s` zeigt alle vier Eingriffe.

Das optionale Feld `"split":[[0,1],[0,8]]` steht auf der Ebene des Teils neben `shape` und `ops`. Jeder Eintrag halbiert die Kante zwischen zwei aktuellen Punktindizes. Auf die Reparatur folgen Teilungen, eine optionale Fase mit `"bevel":[0,1,0.25]` und zuletzt `ops`. Nach einer Reparatur zählen die verdichteten Indizes. Neue Punkte werden angehängt. Eine Teilung ergänzt zwei Dreiecke. Eine Fase an einer konvexen 90°-Kante mit freien senkrechten Enden ergänzt vier Dreiecke. Das lokale Netz muss vor jeder Bearbeitung gültig sein.

### Mengenoperationen

Im Wurzelobjekt ist zusätzlich `"boolean":"union"`, `"boolean":"intersection"` oder `"boolean":"difference"` erlaubt. Die beiden Einträge in `parts` ergeben in dieser Reihenfolge A und B. Die Operation verwendet die vollständig transformierten Körper. Die Differenz zieht B von A ab. Ohne `boolean` bleiben die Teile unabhängig. Nur zusammen mit `boolean` ist eine weitere `"bevel":[a,b,breite]` auf der Wurzelebene erlaubt. Sie verwendet die neuen Indizes der einzigen Ergebnishülle und eine Breite in Metern.

`theo -f examples/kammer.json -s` liefert für [diese Kammer](../../../examples/kammer.json) außen 8 m³ und innen 1 m³. Das Materialvolumen beträgt 7 m³, die gesamte Oberfläche 30 m² und die Außenfläche 24 m². Jede Hülle unter `parts` trägt `role` (`outer` oder `cavity`) und die nullbasierte `component`. Volumina je Hülle sind positiv. An der Materialgrenze schreibt Theo die Wicklung der Innenhüllen umgekehrt. Bei glTF und GLB stehen zusätzlich `component` und `cavity` in den Knoten unter `extras`. Reparaturprotokolle der Eingaben stehen bei Mengenoperationen separat in `input_repairs`.

Der [Ergebnisvertrag](../../../docs/vertrag-0.2b.md) definiert acht Kontaktarten und fünf Ergebnistypen. `contact` bezieht sich auf die Eingaben, `kind` auf das Material nach der Operation. Auch die kurze Erfolgsantwort enthält beide. Eine leere Menge hat `bounds:null`, null Dreiecke und kein exportierbares Netz. Bei reiner Kanten- oder Punktberührung bewahrt die Vereinigung zwei Hüllen als `touching`. Beide Fälle sind ohne `-o` abfragbar.

## Antworten und Sitzungen

Pro Modellierungsauftrag erscheint genau eine JSON-Zeile auf stdout. `spec`, Hilfe und Version sind Text. Ohne Optionen bedeutet `{"ok":true}` Erfolg. `-s` enthält zusätzlich `parts` mit je `id`, `vertices`, `triangles`, `genus`, `area`, `volume` und `bounds`. Die Kennzahlen beschreiben die ursprüngliche f64-Oberfläche, auch bei einer gerundeten Ausgabe. Fehler mit `-s` enthalten mehr Text, soweit verfügbar.

| Schlüssel für `-m` oder hinter `?` | Ergebnis |
| --- | --- |
| `p` | Zahl der Teile |
| `fix` | Summe der Reparaturänderungen, optional auf ein Teil begrenzt. Ohne Reparatur 0 |
| `t`, `n` | Dreiecke, Vertices. Ohne ID die Summe über alle Teile |
| `b` | `[[xmin,ymin,zmin],[xmax,ymax,zmax]]` in m |
| `a`, `v` | Fläche in m², Volumen in m³. Ohne ID für Einzelteile und für das gesamte Ergebnis einer Mengenoperation |
| `g` | Geschlecht einer Hülle. Ohne ID nur bei genau einer Hülle |
| `edges` | Kandidaten für eine Fase bei genau einer Hülle mit höchstens 4.096 Dreiecken. Endflächen und Breite werden erst beim Eingriff geprüft |
| `kind`, `contact` | Ergebnistyp und Kontaktart einer Mengenoperation |
| `components`, `shells`, `cavities` | Zahl der Materialkomponenten, aller Hüllen bzw. der Innenhüllen |
| `exterior` | Außenfläche ohne Innenhüllen in m², in `-s` als `exterior_area` |
| `id.feld` | Für `t`, `n`, `b`, `a`, `v` und `g` je Hülle, etwa `hub.t`. `id.fix` nur ohne Mengenoperation |

Im Modus `-i` liefert jede Eingabezeile sofort die Dreieckszahl oder einen Fehler. `-s` ersetzt die Zahl durch den vollständigen Bericht. `-m` verwendet man nur für Einzelaufrufe. Zeilen dürfen ein neues Programm mit `;` als Trenner, ein einzeiliges JSON-Dokument oder eine der folgenden Aktionen enthalten.

* `^alt=>neu` ersetzt genau einen passenden Text im aktuellen Entwurf. `alt` muss vorhanden, nicht leer und eindeutig sein. `neu` darf leer sein. Ein mehrdeutiger Edit ändert nichts. Ein angenommener Edit, der ungültige Geometrie erzeugt, bleibt im Entwurf und kann repariert werden.
* `?` fragt den letzten **erfolgreichen** vollständigen Bericht ab, `?feld` nur eine Kennzahl. Abfragen bauen das Modell nicht neu und ersetzen keine Datei. Vor dem ersten Erfolg erscheint `no_result`.
* EOF beendet die Sitzung. Ein Fehler setzt den Status auf 2 oder 3. Ein erfolgreicher Neubau setzt ihn auf 0, eine erfolgreiche Abfrage lässt ihn unverändert. Antworten jeder Zeile auswerten.

## Diagnose und gezielte Korrektur

Exit 0 für Erfolg, 2 für Bedienung, Modell oder Ausgabepräzision, 3 für E/A. Das Feld `err` enthält den Code. `at` ist ein nullbasierter UTF-8-Byteoffset. `part`, `vertex`, `face`, `faces`, `edge` und `op` sind nullbasiert und beziehen sich auf die expandierte Eingabe. JSON liefert `path` und, sofern der Parser sie kennt, einbasierte `line` und `col`. `need` nennt die erwartete Form oder Anforderung.

| Code | Nächster Schritt |
| --- | --- |
| `cli`, `input`, `utf8`, `format`, `same_file`, `io` | Flags, Kodierung, Endung und getrennte, zugängliche Pfade prüfen |
| `topic` | Unbekanntes Hilfethema. `at` ist hier der nullbasierte Index des Arguments hinter `spec`. |
| `json`, `version`, `syntax`, `undefined` | Angezeigten Ort, Feldnamen, verpflichtende Parameter oder Definition vor der Verwendung korrigieren |
| `id`, `duplicate_id`, `parts`, `unknown_id`, `metric` | Namen nach Expansion, Teilezahl und Abfragebereich prüfen |
| `param`, `transform`, `coordinate` | Wertebereich, Einheiten, numerische Auflösung und Transformationsreihenfolge prüfen |
| `limit`, `budget` | Aufwand oder Budget prüfen. Nur bei gleicher Zielqualität vereinfachen |
| `operands`, `bevel_result` | Genau zwei Eingabeteile kombinieren. Die Fase nach dem Schnitt benötigt `kind` gleich `single` |
| `bevel_edge`, `bevel_width`, `bevel_precision` | `why` und das Kantenpaar prüfen. `coplanar` bezeichnet eine ebene Diagonale. Eine positive Breite muss strikt unter `max_exclusive` liegen. Die Grenze steht in der Eingabeeinheit, `unit` bei mm oder cm |
| `construction` | `why` und `stage` prüfen. Ein mehrdeutiger Rand oder eine beim Runden entartende Fläche kann kein gültiges Netz liefern |
| `empty_result`, `touching` | Zuerst ohne `-o` messen und die Kontaktart der Eingaben prüfen |
| `empty`, `index`, `degenerate`, `duplicate_face` | Eingabe des betroffenen Rohmeshes prüfen |
| `edge`, `split_precision` | `edge` und den nullbasierten Teilungsschritt `split` prüfen. Endpunkte müssen benachbart und die Halbierung muss in f64 ausreichend genau darstellbar sein. |
| `non_orientable` | Widersprüchliche Orientierung entlang eines Zyklus. Die angegebene Kante und ihre Nachbarschaft in der Eingabe untersuchen. |
| `topology` | `boundary`, `non_manifold_edges`, `winding`, `unused`, `bad_fans` oder `components` beachten. An der ersten gemeldeten Kante oder Ecke beginnen |
| `intersection`, `orientation` | Betroffene Dreiecke oder negative bzw. unzuverlässige Volumenorientierung prüfen. Nur bei konsistent invertierter Hülle die gesamte Wicklung umkehren |
| `precision` | Modell nach Rücksprache mit den Zielmaßen zentrieren oder OBJ wählen. Keine ungültige f32-Datei erzwingen |
| `not_found`, `ambiguous`, `no_result` | Eindeutigen Änderungsbereich wählen oder erst ein gültiges Programm senden |
| `geometry`, `export` | Mit `-s` Details abfragen. Unbekannte Codes als Fehler behandeln |
| `look` | `path` und gegebenenfalls `line` und `col` in der [Gestaltung](bilder.md) prüfen. Namen, Kamera, Grenzen und Ausgabeformat beachten |

## Grenzen und Formate

- Höchstens 8 MiB UTF-8 pro Auftrag oder Sitzungszeile und Entwurf. 1–256 Teile, höchstens 256 Vorlagen, maximal 128 Transformationen pro expandiertem Teil einschließlich Platzierung durch Generator und Muster sowie einer etwaigen Umrechnung aus Zentimetern oder Millimetern.
- Teilungen und die lokale Fase zählen zusammen mit Transformationen gegen das Limit von 128. Höchstens 1.000.000 Vertices und Dreiecke über die gesamte Szene. `--max-tris` begrenzt sowohl die Eingabesumme einschließlich Teilungen und lokaler Fasen vor möglichen Löschungen als auch die fertige Ausgabe einschließlich Ergebnisfase. Ein früher Fehler kann die nötige Anzahl bis einschließlich des gemeldeten Teils angeben. Keine automatische Auflösungsreduktion.
- Für allgemeine Dreiecksschnitte gelten zusammen 65.536 Eingabedreiecke, 131.072 unterschiedliche Punkte, 512 Schnittpunkte je Dreieck, 262.144 Dreieckskontakte und acht Millionen gezählte Arbeitsschritte. Einfache Fälle wie getrennte Hüllboxen, identische Netze und nachgewiesene achsenparallele Quader verwenden eigene Verfahren.
- Koordinaten nach Transformation sind null oder liegen betragsmäßig zwischen `1e-60` und `1e30` Metern. Zusätzliche Konditionsprüfung für Flächen und Volumen. Höchstens 32 Millionen überlappende Dreiecksboxpaare pro Hüllenprüfung.
- OBJ ist dezimal, Z oben, in Metern mit globalen einsbasierten Indizes und benannten Objekten. STL ist binär, Z oben, mit berechneten Flächennormalen. STL hat keine verbindliche Maßeinheit oder Teilebenennung.
- GLB und glTF 2.0 sind eigenständige Dateien mit einer Geometrie je Teil. Für Y oben gilt `(x,y,z) → (x,z,−y)`. Das Textformat bettet den Puffer als Base64 ein.
- STL, GLB und glTF verwenden f32-Positionen. Wenn Rundung die Geometrie verändert, prüft Theo sie erneut und weist umgeklappte Flächen oder eine Änderung von Fläche oder Volumen um mehr als 0,1 % zurück. Feinere örtliche Toleranzen separat prüfen.
- Bei Mengenoperationen prüft Theo zusätzlich den Abstand der gerundeten Hüllen auf Kontakte und das gesamte Materialvolumen auf höchstens 0,1 % Abweichung. Für normale Baugruppen gibt es keine Kontaktprüfung zwischen Teilen. Exakte CAD-Kurven und Lochfüllung bleiben offen.
- PNG und die optionalen Materialattribute in GLB/glTF verwenden eine [separate Gestaltung](bilder.md). Bei PNG liefern `-m image`, `-s` oder in der Sitzung `?image` die Bild- und Kameradaten. Maßgeblich für Modellkennzahlen bleibt das geometrische Netz vor der Aufteilung an UV-Nähten und scharfen Kanten.
