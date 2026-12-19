# Theo 0.5.0 auf Windows · Korrekturen und Bauzeiten

Am 19. Dezember 2026 lief der [festgelegte Test](plan-0.5.md) auf einem Ryzen 9 7950X unter Windows mit 32 logischen Prozessoren. Die Version löste alle 60 vorgesehenen parametrischen Korrekturen. Im Handwagenvergleich mit dem schnelleren der beiden Blender-Skripte lag 0.5 beim Aufbau erstmals vorn. Die Tests messen zwei unterschiedliche Dinge. Die Geschwindigkeit des Handwagens ist eine Eigenschaft des Modellaufbaus. Sie misst keinen Dialog mit einem Sprachmodell.

## Was Theo korrigieren kann

Die [Werklok](../examples/agent/werkstatt.theo) hat 239 Bauteile und 27.464 Dreiecke. Der [Auftrag](../examples/agent/lok.json) erlaubt fünf Stellgrößen. Für die Geometrie, die Sichtbarkeit aus zwei festen Kameras und die Größe der Baugruppe gelten insgesamt zehn Bedingungen.

| Vorher | Nach fünf angenommenen Vorschlägen |
| --- | --- |
| ![Werklok mit zu hohem Dach und zu kurzem Kessel](bilder05/vorher.png) | ![Alle Räder stehen auf den Schienen](bilder05/lok.png) |

| Prüfung | Anfang | Ergebnis |
| --- | ---: | ---: |
| Abstand jedes Radreifens zur Schiene | 9 mm | 0 mm |
| Abstand der beiden vorderen Achsen | 92 mm | 61 mm |
| Kessellänge | 80 mm | 137 mm |
| Mitte des Dachlüfters über der Bezugsebene | 181 mm | 155 mm |
| Sichtbare Schlotrohrhöhe von vorn | 16 px | 40 px |

Beim [Import in Blender 5.3](../benchmarks/v05-pc/import-agent.json) hatten alle sechs Radreifen im korrigierten Export genau 0 m Abstand zur Schienenoberseite. Der größte Fehler einer Koordinate der 239 Begrenzungsrahmen lag unter 0,00000001 m. Die gestaltete GLB enthielt sieben Materialien und 14 texturierte Teile. Der [externe glTF-Test](../benchmarks/v05-pc/khronos-agent.json) fand in beiden gestalteten Modellen und im reinen Geometrieexport keine Fehler oder Warnungen. Das ist ein statisches Anschauungsmodell. Kraftübertragung, Befestigungen, Kontakte zwischen sämtlichen Teilen und Fertigungsreife waren keine Ziele.

Der [Median aus 21 Läufen](../benchmarks/v05-pc/lok-time.json) nach drei Warmläufen beträgt 299,41 ms für die lokale Suche einschließlich Geometrieprüfung, Kontrolle der GLB-Präzision und Auswertung der beiden ID-Bilder pro Versuch. Die Messung des aufrufenden Prozesses einschließlich Start ergibt 314,07 ms. Die hochwertigen Vorschaubilder und der Dateiexport liegen außerhalb dieser Suche. Die Messpunkte des ausgewählten Laufs dokumentieren die erste Prüfung nach 130,71 ms und den letzten geprüften Vorschlag nach 299,35 ms.

## Erster Durchlauf der reservierten Aufträge

Die Parameter wurden vor der Implementierung festgelegt und erst beim Kandidaten `0.5.0-candidate` geöffnet. Die Familien waren bekannt. Die [Auftragsdatei](../tools/measure/heldout_v05.json), [Originalantworten](../benchmarks/v05-pc/agent/capture.json) und [Auswertung](../benchmarks/v05-pc/agent/summary.json) sind inzwischen ein offener Regressionstest. Es handelt sich um eine interne Prüfung mit endlicher Auswahl von Zielen und Zahlenrastern.

| Fälle | Erfolgskriterium | Ergebnis |
| --- | --- | ---: |
| 60 fehlerhafte Modelle | Alle Ziele im vorgegebenen Budget lösen | 60/60 |
| Davon beim ersten Änderungsvorschlag | Genau ein Versuch genügt | 42/60 |
| 12 richtige Modelle | Quelltext unverändert lassen | 12/12 |
| 24 bewusst unerfüllbare oder begrenzte Fälle | Richtiger Abbruchgrund und erwarteter bester Stand | 24/24 |

Die 24 Abbrüche verteilen sich auf sechs Stagnationen, sechs ausgeschöpfte Änderungsbudgets, sechs erschöpfte Suchmöglichkeiten, drei Zeitgrenzen und drei Textbudgets. Insgesamt wurden 74 Vorschläge angenommen und 76 verworfen. Ein Prüfprogramm bewertete die 96 Ausgangszustände und sämtliche 150 Vorschläge erneut in separaten Aufrufen. Wiederholungen mit der Mindestversion von Rust lieferten identische Antworten, Werkzeugdialoge und Erfolgskriterien.

Die [Entwicklungsläufe](../benchmarks/v05-pc/development.json) wurden getrennt ausgewertet. Für dieselben 160 bekannten Beispiele stieg die Zahl gelöster erster Versuche nach Auswertung linearer Maßbeziehungen von 0 auf 112. Vorher und nachher wurden alle 160 innerhalb des Budgets gelöst. Ein zusätzlicher Entwicklungslauf mit anderen Parametern ergab 900 erste Treffer bei 1.280 gelösten Aufgaben.

### Kosten der 96 Aufgaben

Das Messwerkzeug zählt `o200k_base`. Die Zeilen der Tabelle sind alternative Arten desselben Austauschs. Sie dürfen nicht summiert werden.

| Umfang | Text-Tokens |
| --- | ---: |
| CLI mit Auftrag, Modell und kompakter Antwort samt Ergebnistext | 19.439 |
| CLI mit allen Versuchen | 35.499 |
| [MCP-Dialog](../benchmarks/v05-pc/agent/mcp.json) mit Verbindungsaufbau, Werkzeugliste und Versuchen | 44.181 |
| Derselbe Dialog mit einmalig geladenem Skill, Agentenreferenz, v3-Anleitung und Kurzhilfe | 50.979 |

Die Vorschläge einschließlich ihrer Ergebnisse belegen darin 6.413 Tokens, davon 3.437 für verworfene Versuche. Die lokale Bildauswertung plante 786.432 ID-Pixel ein. Es gab weder übertragene Bilder noch Sprachmodellaufrufe. Die Byteobergrenze der Suche betrifft nur die Änderungszeilen. Die Textzahlen darüber sind gemessene Übertragungsmengen und keine Rechnung eines Cloud-Dienstes. Der [Adaptertest](../benchmarks/v05-pc/mcp-check.json) umfasst 27 Anfragen, zwei Benachrichtigungen und acht zurückgewiesene Eingaben. Die Antworten der gültigen Aufträge stimmen mit der CLI überein.

Die älteren Vergleichsaufgaben bleiben getrennt. Bei 24 [Sprachaufgaben](../benchmarks/v05-pc/language.json) waren es 75,0 % weniger Skript-Tokens als bei vollständigen Blender-Programmen. Bei sechs [Farbaufgaben](../benchmarks/v05-pc/color.json) waren es 234 statt 1.404 für die kurzen Programme bei 239.744 übereinstimmenden Pixeln. Das sind 83,3 %. Für die erste erfolgreiche Sitzung betrug der Vorteil bei den [Grundfällen](../benchmarks/v05-pc/session-base.json) 72,01 %, bei den [Varianten](../benchmarks/v05-pc/session-variants.json) 61,15 % und beim [Handwagen](../benchmarks/v05-pc/session-wagon.json) 49,56 %. 90 % Skriptersparnis und durchgehend 70 bis 90 % Gesamtersparnis sind weiter offen. Ein frei modellierender KI-Agent wurde nicht verglichen.

## Der Handwagen mit parallel gestarteten Programmen

[Alle Einzelmessungen und Importprüfungen](../benchmarks/v05-pc/paired.json) stammen aus vier Modi mit je 21 gültigen Messpaaren pro Version nach drei Warmläufen. Die Versionen wechselten sich ab. Ein bereits geladenes Theo und ein Blender 5.3.0 im Hintergrund erhalten je ein Skript für denselben 106-teiligen Wagen. Die Startdifferenz lag bei höchstens 16,5 µs. Die Uhr endet mit der Antwort an den aufrufenden Prozess. Die Messwerte schließen Programmstart, Beleuchtung der Bilder und Videobearbeitung aus.

| Blender-Skript und Aufgabe | Theo 0.4 | Blender gegen 0.4 | Theo 0.5 | Blender gegen 0.5 |
| --- | ---: | ---: | ---: | ---: |
| Daten-API, Aufbau | 8,41 ms | 5,94 ms | 1,51 ms | 6,00 ms |
| Daten-API, Aufbau und GLB | 20,06 ms | 25,09 ms | 7,98 ms | 25,44 ms |
| Standardoperatoren, Aufbau | 9,86 ms | 146,70 ms | 1,86 ms | 147,34 ms |
| Standardoperatoren, Aufbau und GLB | 26,05 ms | 200,32 ms | 9,63 ms | 199,73 ms |

Das [direkte Blender-Skript](../tools/measure/wagon_data.py) verwendet 17 Netze für die 106 Objekte. Beim reinen Aufbau gewann es alle 21 Vergleiche gegen 0.4. Gegen 0.5 gewann Theo alle 21. Mit ungerundeten Medianen ergibt sich für 0.5 der Faktor 3,98 beim Aufbau und 3,19 einschließlich Export gegenüber diesem Blender-Skript. Das ist keine allgemeine Rangfolge von 3D-Programmen. Der Import ergab in Theo 7.524 und in Blender 7.436 Dreiecke bei unterschiedlicher Dreieckszerlegung. Die größte gemessene Abweichung der Oberflächenstichproben lag bei 0,122 µm. Die Stichproben beweisen keine globale Fehlergrenze.

## Getrennte Laufzeiten ohne gleichzeitiges Blender

Die [Rohdaten](../benchmarks/v05-pc/speed.json) enthalten 31 Wiederholungen jeder Kombination plus drei Warmläufe. Gemessen wurde die Antwortzeit in einer laufenden Sitzung. Zeiten in Millisekunden, Median.

| Aufgabe | Aufbau 0.4 | Aufbau 0.5 | Mit GLB 0.4 | Mit GLB 0.5 |
| --- | ---: | ---: | ---: | ---: |
| Ein Würfel | 0,031 | 0,031 | 1,860 | 1,858 |
| 32 einfache Quader | 0,173 | 0,181 | 3,071 | 3,050 |
| Einzelne Kugel | 3,851 | 3,832 | 9,568 | 9,552 |
| Handwagen | 7,309 | 1,283 | 18,488 | 6,310 |
| Himmelsuhr | 71,618 | 6,944 | 157,377 | 23,272 |
| 96 Zylinder | 49,151 | 5,229 | 103,625 | 15,427 |

Beim Aufbau der 32 Quader stieg der Median um 8,2 µs. Die Einzelkugel blieb nahezu gleich schnell. Ein Modell muss genügend unabhängige Arbeit enthalten. Die [Threadreihe](../benchmarks/v05-pc/workers.json) zeigt bei 96 Zylindern weiteren Nutzen bis 32 Threads. Beim Wagen helfen mehr als zehn parallele Aufgaben kaum. Der Standard liegt bei höchstens 16, `THEO_JOBS` erlaubt bis zu 32. Die Einstellung für Bildberechnungen ist unabhängig.

## Rückwärtskompatibilität und Wiederholung

* [Compiler und Tests](../benchmarks/v05-pc/environment.json) mit Rust 1.100.1 und 1.85.0, jeweils Debug und Release mit je 233 bestandenen Tests. Das getrennte Messwerkzeug bestand 13 Tests pro Profil. Format, Clippy und Dokumentation wurden geprüft. Das ist eine Windows-Messung.
* [Migration](../benchmarks/v05-pc/migration.json) mit 684 Fällen, davon 644 Exporte und 40 erwartete Ablehnungen. Die Planansicht ergab 659 gültige und 25 abgewiesene Fälle. Keine unerwartete Abweichung nach Ausgleich der Versionsangabe. Dazu kommen 32 Gestaltungs- und Bildvergleiche.
* [Bildtests](../benchmarks/v05-pc/images.json) mit 336.512 analytisch geprüften Pixeln sowie neun Referenzbildern. Zwischen den beiden Rust-Versionen stimmten 551 Geometriefälle und die neun Bilder überein. Der [externe Bildvergleich](../benchmarks/v05-pc/import.json) prüfte zusätzlich 100.096 Pixel nach dem Import in Blender.
* Der Validator meldete keine Fehler oder Warnungen bei [96 Standarddateien](../benchmarks/v05-pc/khronos.json), [106 gestalteten Dateien](../benchmarks/v05-pc/khronos-styled.json) und den zwei gesonderten Millionen-Netzen. Die Befehle stehen im [Messprotokoll](benchmarks.md).

Die Suche kann ein gemeinsames Ziel verfehlen, wenn der Weg dorthin eine vorübergehende Verschlechterung erfordert. Die Zeitgrenze wird zwischen Arbeitsschritten ausgewertet. Ein aufwendiger Einzelschritt kann sie überschreiten. Vor einem Einsatz in Spielen fehlen unter anderem messbare Detailstufen, Kollisionskörper und ein echter Importtest im Zielprojekt.
