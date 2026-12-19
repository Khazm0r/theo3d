# Aufträge an Theo 0.5

`theo agent` prüft messbare Ziele an einem bestehenden Entwurf. Die lokale Suche kann freigegebene Zahlen ändern. Sie ruft kein Sprachmodell auf, erfindet keine zusätzlichen Teile und trifft kein Geschmacksurteil. Vorher mit `theo spec agent goals budget` die verfügbare Schnittstelle prüfen. Zum Entwerfen siehe [v3](v3.md) und [Bilder](bilder.md).

## Schnellstart

Diesen Auftrag als `probe.json` speichern.

```json
{"v":1,"model":"v3;w=4mm;b(w)","edit":{"w":[1,20,1]},"goals":[{"metric":"size.x","target":0.012,"tol":1e-8}]}
```

```text
theo agent probe.json --check
theo agent probe.json --trace --source -o wuerfel.glb
```

Die erste Zeile meldet `got` von 0,004 m, ein offenes Ziel und Rückgabewert 4. Die zweite liefert `v3;w=12mm;b(w)` und eine GLB. Ein neuer Aufruf startet beim ursprünglichen Auftrag. JSON aus der Standardeingabe wird mit `theo agent -` gelesen. Bei einem getrennten Modell die Eigenschaft `model` weglassen und `-f entwurf.theo` angeben.

## Einen Auftrag formulieren

1. Die unveränderlichen Eigenschaften als Ziele aufnehmen. Teile benennen, z. B. `parts(Links=b(w),Rechts=b(w)@x(d))`. Für geometrische Größen eine sinnvolle Toleranz wählen. Maße und Bildausschnitte am Original prüfen.
2. In `edit` nur freigegebene numerische v3-Bindungen angeben. `"w":[1,20,1]` erlaubt 1 bis 20 einschließlich, Schritt 1 in der Einheit der Bindung. Der aktuelle Wert muss auf dem Raster liegen. Kommentare, Ausdrücke, ursprüngliche Einheiten und alle anderen Zeichen bleiben erhalten. Modelle ohne Änderungen lassen sich auch in älteren Eingabeformaten prüfen.
3. Pro Ziel `target` mit optionalem `tol` oder `min`, `max` oder beide Grenzen festlegen. `via` nennt mögliche Stellgrößen für offene Ziele. `via:[]` beobachtet und schützt das Ziel, regt selbst keine Änderungen an. Die Suche nutzt die Vereinigung der Stellgrößen offener Ziele. Eine Änderung kann mehrere Ziele beeinflussen. Ohne `via` verfolgt Theo direkte Teilnamen und ihre Datenabhängigkeiten. Bei Bildern können andere Teile die Sicht verdecken. Bei anfangs ungültiger Geometrie werden die zugelassenen Parameter am Fehlerort bevorzugt. Für ein verbindliches Änderungsverbot den Parameter aus `edit` entfernen.
4. `--check` misst nur den Entwurf. Bei `ok:false` zuerst `error`, `open` und `stop` lesen. `got` und die Indizes in `open` folgen der Reihenfolge von `goals` ab null. `delta` ist die vorzeichenbehaftete Reststrecke bis zum erlaubten Intervall. Bei einem Bild bezeichnet `visible_rect` den sichtbaren Bereich oder `null`. `suspects` benennt mögliche Ursachen eines Eingabefehlers, `repair_order` die erlaubte Reihenfolge für Versuche.
5. Die Suche mit `--trace` beobachten. `--source` liefert den besten gültigen Text oder `null`. Eine unvollständige Lösung nur nach bewusster Entscheidung mit `--best -o datei.theo` speichern. Erfolg gilt nur für die tatsächlich angegebenen Ziele.

| Messwert | Bezug |
| --- | --- |
| `size.x`, `min.x`, `max.x`, `center.x` | Ausdehnung, Grenzen und Mittelpunkt der achsenparallelen Hüllbox. Auch Y und Z mit kleinem Achsensuffix. Szene oder `part`. |
| `gap.x`, `offset.x` | Von `part` A nach `other` B. B.min − A.max bzw. B.center − A.center. Auch `.y` und `.z`. Ein negativer Abstand entlang einer Achse beweist keine räumliche Kollision. |
| `triangles`, `vertices` | Dreiecke und Punkte der Szene oder eines Teils. |
| `area`, `volume`, `genus` | Oberfläche, Volumen, Anzahl der Henkel einer Hülle. Bei mehreren Einzelteilen `part` wählen. Mengenoperationen liefern auch Gesamtfläche und Materialvolumen. |
| `parts`, `components`, `cavities` | Anzahl der Hüllen, Komponenten und Innenräume. Die letzten beiden verlangen ein boolesches Ergebnis. |
| `pixels`, `coverage` | Sichtbare Bildpunkte oder Anteil von 0 bis 1. Optionales `rect:[x,y,w,h]` in Pixeln ab links oben. |
| `width`, `height`, `border` | Breite, Höhe und Anzahl der am Bildrand sichtbaren Pixel. Bei vollständiger Verdeckung jeweils null Pixel. |

Längen in m, Flächen in m², Volumen in m³. Bei Bildern sind `view` im Ziel und eine feste Kamera in `views` erforderlich. Beispiel für zwei Ansichten eines Quaders

```json
{"v":1,"model":"v3;w=4mm;t=6mm;b(w,t,8mm)","edit":{"w":[2,40,2],"t":[2,40,2]},"views":{"front":{"height":0.128},"top":{"height":0.128}},"goals":[{"view":"front","metric":"width","target":18,"via":["w"]},{"view":"top","metric":"height","target":24,"via":["t"]}]}
```

Erwartet werden 18 und 24 Pixel. `height` in der Kamera bezeichnet die orthografische Bildhöhe in Metern. Standardmäßig liegt `target` bei `[0,0,0]` und `size` bei `[128,128]` Pixeln. Möglich sind `front`, `back`, `left`, `right`, `top`, `bottom` und `iso`. Gemessen wird die vorderste sichtbare Teilnummer am Pixelzentrum. Kameras und Materialien für die präsentierte Endansicht ändern die Messkameras nicht.

## Ablauf und Grenzen

* Der Ausgangszustand wird einmal geprüft. Jede Änderung durchläuft die Geometrieprüfung, die Prüfung der GLB-Präzision und alle angeforderten Messungen. Bei einem ungültigen Anfang darf der erste gültige Vorschlag übernehmen. Danach muss mindestens ein Ziel näher kommen und keines darf sich vom erlaubten Bereich entfernen. Die Suche kennt Schätzungen für einfache Maßbeziehungen, Messproben, gekoppelte Schritte und diskrete Intervalle. Sie ist kein Beweis globaler Optimalität.
* `--trace` enthält die Ausgangsmessung, Bearbeitungsstellen und eine Zeile je Versuch. `n` zählt ab 1, `parent` ist der letzte akzeptierte Stand mit 0 als Anfang, `set` enthält die vorgeschlagenen Literale. `delta` im **Versuch** enthält Paare aus Zielindex und neuem Messwert. `improved` und `recovered` übernehmen den Vorschlag. `invalid`, `regression` und `unchanged` verwerfen ihn. `blocked` benennt die verschlechterten Ziele. `best` ist die Nummer des letzten akzeptierten Stands.
* `budget` hat die Vorgaben `{"changes":48,"tokens":16384,"ms":30000,"stall":16}`. Auch verworfene Änderungen zählen. `changes` zählt geänderte Felder über alle Versuche, `stall` aufeinanderfolgende Versuche ohne Fortschritt. `tokens` begrenzt das Änderungsprotokoll konservativ. Ein Byte des kompakten UTF-8-JSON einschließlich LF wird als höchstens ein Token gerechnet. Vor dem Versuch wird Platz für die größtmögliche Antwort reserviert. `required_bound` weist den erforderlichen Gesamtbetrag aus. Das begrenzt weder Modelltext, Erstprüfung und Schlussbericht noch die Kosten eines externen Assistenten. Die reale Zählung mit `o200k_base` erfolgt getrennt.
* `ms` ist eine weiche Frist pro Aufruf ab der ersten Prüfung einschließlich Wiederholung und Schreiben der Zwischenstände. Ein laufender Geometrie- oder Bildschritt wird beendet. Auch bei null wird der Anfang geprüft. Einlesen, Zielausgabe und Belegbilder liegen außerhalb dieser Uhr. `-s` ergänzt Ablaufzeit und Cache, `--trace -s` zusätzlich `runtime.measured_ms` ab der ersten Prüfung, gefolgt von allen Versuchen. Zeitfelder gehören nicht zum reproduzierbaren Protokoll.
* Höchstens 768 KiB Auftrag, 512 KiB Text, 16 Parameter, 32 Ziele, 7 Kameras mit bis zu 512 × 512 Pixeln. Zahlbeträge bis 10⁹, bis zu zwölf Dezimalstellen und eine Million Schritte je Raster. `max_tris` begrenzt das Modell bis 1 000 000 Dreiecke. Maximal 512 Änderungen, 2 000 000 Protokolleinheiten, 3 600 000 ms und 512 Versuche ohne Fortschritt.
* Rückgabewerte sind 0 für `solved`, 4 für offene Arbeit, 2 für einen fehlerhaften Aufruf oder ein unpassendes Journal und 3 für Dateifehler. `paused` bedeutet Prüfen oder bewusste Pause. `time`, `changes`, `tokens` und `stalled` bezeichnen ausgeschöpfte Budgets. `locked` meldet fehlende Änderungsrechte. `exhausted` bedeutet, dass die Suchstrategie keinen weiteren Vorschlag findet.

## Wiederaufnehmen und kontrollieren

Aus dem Stamm von Theo mit neuen Zieldateien und einem noch nicht vorhandenen Belegordner

```text
theo agent examples/agent/abstand.json --trace --source
theo agent examples/agent/grenze.json --best -o teil.theo
theo agent examples/agent/lok.json -f examples/agent/werkstatt.theo --steps 2 --checkpoint stand.json
theo agent examples/agent/lok.json -f examples/agent/werkstatt.theo --resume stand.json --trace --evidence pruefung -o lok.theo
theo -f lok.theo --look examples/agent/lok.look.json -o lok.glb
```

Das [Abstandsbeispiel](../../../examples/agent/abstand.json) erfordert eine gemeinsame Verschiebung auf −16 und +16 mm. Eine einseitige Verschiebung verletzt das Zentrum. Beim [Grenzfall](../../../examples/agent/grenze.json) bleibt der bestmögliche Wert bei 9 mm, der Aufruf endet mit 4. Die [Lok](../../../examples/agent/lok.json) pausiert nach zwei Vorschlägen mit 4. Beim Fortsetzen werden alle aufgezeichneten Beobachtungen und Entscheidungen erneut berechnet und verglichen. Auftrag einschließlich ursprünglichem Quelltext und Theo-Version beibehalten. Die Budgets dürfen steigen. Die erneute Berechnung kostet Zeit, verbraucht die aufgezeichneten Änderungen nur einmal und liefert bei ausreichender Zeit dasselbe Ergebnis. Die Prüfung ersetzt keine Signatur und keinen Schutz vor dem Entfernen ganzer Journale.

`--evidence` schreibt Eingabe, gültigen besten Stand, Bericht und bei verfügbaren Modellen die festen Ansichten als Vorschau und Graustufen-PNG mit 16 Bit je Pixel. 0 steht für Hintergrund, die Teile folgen `id_from_1` ab 1. Die Lok erreicht 61 mm vorderen Achsabstand, 137 mm Kessellänge und 40 sichtbare Schornsteinpixel. Sie ist ein statisches Anschauungsmodell. Kraftübertragung, Befestigungen, Kollisionsfreiheit und Fertigungstoleranzen sind nicht Bestandteil dieses Auftrags.

Für die Anbindung an einen Assistenten gibt es einen getrennten [MCP-Adapter](../../../tools/mcp/README.md).
