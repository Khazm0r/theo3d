# Theo 0.3.0 auf dem Ryzen 9 7950X

**19. Dezember 2026 · Windows x64 · lokaler Stand**

Theo unterstützt wiederholte Schnitte, Fasen mit zwei unterschiedlichen Breiten und eine parametrische Sprache. Die vorhandenen Befehle behalten ihre Bedeutung. Die [Anleitung](../skills/theo/references/v3.md) enthält Beispiele, Grenzen und das JSON-Format. Grundlage für die Abnahme sind der [vorab festgelegte Plan](plan-0.3.md) und die [Rohdaten](../benchmarks/v03-pc).

## Ein Entwurf, 13 Teile

![Getriebe aus dem exportierten Dreiecksnetz, Kontrollansicht in Blender](getriebe.png)

`theo -f examples/getriebe.theo -o getriebe.glb -m t` erzeugt **8.532 Dreiecke**. Das [Programm](../examples/getriebe.theo) baut eine 216 × 142 mm große Lagerplatte, ein Rad mit 24 Zähnen, ein Ritzel mit 16 Zähnen, zwei Wellen, zwei Bunde, zwei Köpfe und vier Bolzen. Der Plan enthält 194 Knoten. Darunter sind 43 Vereinigungen, 34 Differenzen und sechs lokale Fasen. Eine Vorlage für die Zähne genügt für beide Räder. Die Ausgabe behält die Teile getrennt. Das [Blender-Skript](../tools/measure/drive_probe.py) ergänzt nur für das Bild Materialien, Licht, Kamera und Untergrund.

Die [Prüfung der exportierten GLB](../benchmarks/v03-pc/roundtrip.json) fand bei 76 der 78 Teilepaare getrennte Oberflächen. Zweimal liegen Welle und Kopf wie vorgesehen bei z = 14 mm aneinander. Über einen Zahnabstand entstanden in 121 Stellungen von 0 bis 15° am Rad und 0 bis −22,5° am Ritzel keine Überschneidungen der Räder. Der kleinste **abgetastete** Abstand eines Eckpunkts zur Gegenfläche im Eingriffsbereich war 0,369 mm. Das ist keine Untergrenze für alle Winkel oder Kantenabstände. Die Zähne haben ebene Flanken. Kraftübertragung, Fertigungstoleranzen und Tragfähigkeit wurden nicht nachgewiesen.

## Was die neue Sprache spart

Die [24 Aufgaben](../tools/measure/language.json) enthalten je ein kurzes und ein ausführliches Theo-Programm, einen ausgeschriebenen JSON-Plan, ein Blender-Python-Skript und einen absichtlich eingefügten Fehler. [Gezählt](../benchmarks/v03-pc/language.json) wurde der Programmtext mit `o200k_base`. Die vollständige Blender-Spalte enthält Import und Zurücksetzen der Szene. Die Fragmentspalte setzt eine leere Szene und den Import voraus. Die Skriptzahlen lassen die jeweilige Exportanweisung, Shell und Werkzeughülle weg.

| Aufgaben | Theo kurz | Theo benannt | JSON v3 | Blender vollständig | Blender Fragment |
| --- | ---: | ---: | ---: | ---: | ---: |
| 12 Entwicklungsfälle | 255 | 349 | 765 | 1.091 | 911 |
| 12 Kontrollfälle | 279 | 367 | 795 | 1.045 | 865 |
| Alle 24 | **534** | 716 | 1.560 | 2.136 | 1.776 |

Die Kurzform spart über alle Aufgaben **75,00 %** gegenüber den vollständigen Blender-Programmen und **69,93 %** gegenüber den Fragmenten. In der Kontrollgruppe sind es 73,30 % beziehungsweise 67,75 %. Gegenüber den benannten Aufrufen beträgt die Ersparnis 25,42 %, gegenüber den JSON-Plänen 65,77 %. Das Ziel von 90 % Skriptersparnis bleibt offen. Der frühere [PC-Cloud-Vergleich](pc-0.2a.md) misst eine andere Version und andere Aufgaben.

Alle 72 Varianten ergaben die vorgegebenen Pläne sowie aufgabenweise bytegleiche GLBs. **24 von 24** mit Blender 5.3.0 unabhängig erstellten Vergleichsmodellen bestanden den [Geometrieabgleich](../benchmarks/v03-pc/surfaces.json). Der größte gemessene Abstand der Oberflächenstichproben war 0,185 µm. Die größte relative Abweichung lag beim Volumen unter 3,30 × 10⁻⁷ und bei der Fläche unter 1,92 × 10⁻⁷. Stichproben und Integralgrößen erlauben verschiedene korrekte Triangulierungen.

Die separat gezählten Aufgabenbeschreibungen, JSON-Eingaben und tatsächlichen Antworten ergeben **1.421 Tokens** für die 24 gültigen Erstanfragen. Mit einem vorbereiteten Fehler und anschließender Reparatur pro Aufgabe sind es **2.515 Tokens**. Bei allen 24 Fehlern blieben Datei und Messwerte erhalten. Je eine Ersetzung stellte das vorgesehene Modell wieder her. Eine gezielte Abfrage der Dreieckszahl kostete über alle Fälle 192 Tokens, der Abruf sämtlicher Messwerte 4.772. Der einmalige Prozessstart kostet 17 Tokens zusätzlich. Die [Anleitung für Agenten](../skills/theo/SKILL.md) umfasst 483 Tokens, die vollständige Befehlsausgabe `theo spec` 1.306. Die [Dateiprüfung](../benchmarks/v03-pc/guide-costs.json) bestätigt die [Kontextkosten](../benchmarks/v03-pc/context.json) anhand der tatsächlich gespeicherten Texte. Die gezielte Hilfe für Sprache und Signaturen mit `theo spec v3 fn` benötigt 471 Tokens, die kommentierte Getriebevorlage 743. Diese Daten messen vorgegebene Dialoge. Die Fehlerquote und Gesamtkosten eines frei handelnden Agenten sind damit offen.

## Änderungen am Getriebe

Der [Zeitvergleich](../benchmarks/v03-pc/cache.json) umfasst jeweils einen vollständigen Aufbau und sieben aufeinanderfolgende Änderungen. Drei Durchgänge wechselten die Reihenfolge der Sitzungen mit und ohne `--cache-tris 250000`. Jede Zeit schließt die GLB-Prüfung und das Schreiben bis zur Antwort ein. Der Speicher ist ohne Aufrufoption deaktiviert.

| Schritt | Ohne Speicher | Mit Speicher |
| --- | ---: | ---: |
| Erster Aufbau | 1.879,3 ms | 1.862,1 ms |
| Rechte Achse um 0,5 mm versetzen | 1.885,7 ms | 104,6 ms |
| Radius der Fenster verkleinern | 1.859,7 ms | 701,5 ms |
| Innenradius der Bunde vergrößern | 1.854,6 ms | 21,0 ms |

Beim ersten Versetzen der Achse konnten 187 von 194 Schritten wiederverwendet werden. Die gespeicherten Ergebnisse umfassten 126.204 Dreiecke. Das Verhältnis der summierten Medianzeiten betrug über die sieben Änderungen **7,43×** und einschließlich des ersten Aufbaus **4,12×**. In allen 24 Dateipaaren war das Ergebnis bytegleich. Die Beschleunigung hängt davon ab, welche Teile des Plans sich ändern. Ein einzelner Neuaufbau profitiert kaum. Der Vergleich betrifft ausschließlich diese Windows-Sitzungen.

## Rückwärtskompatibilität und Abnahme

| Prüfung | Beobachtung |
| --- | --- |
| [Vergleich mit 0.2b](../benchmarks/v03-pc/migration.json) | 573 Fälle, davon 558 gleiche Exporte und 15 übereinstimmende Ablehnungen. 569 alte Kurzprogramme wurden zusätzlich mit `v1;` geprüft. |
| Plan einlesen und erneut ausführen | 556 gleiche Exporte und 15 gleiche Fehlerklassen. Die beiden Rohnetzaufträge bleiben in JSON v1. |
| [Parser und JSON-Pläne](../benchmarks/v03-pc/environment.json) | 2.097.152 reproduzierbare Varianten, davon 251.194 angenommen und 1.845.958 abgewiesen. Wiederholbarkeit, verfügbare Textpositionen und erneutes Einlesen gültiger Pläne geprüft. |
| [Fünf Quader](../crates/geom/tests/chain_cells.rs) | 524.288 Folgen mit je vier Operationen. Volumen und Oberfläche an zwei Zwischenständen gegen ein unabhängiges ganzzahliges Zellraster geprüft. |
| [Drei Körper](../crates/geom/tests/chain_oblique.rs) und [Körperpaare](../crates/geom/tests/sets.rs) | Je 131.072 Fälle mit je sechs Operationen. Flächen, Volumina, Reihenfolge und Netzprüfung nach räumlichen Drehungen und Verschiebungen verglichen. |
| [Khronos](../benchmarks/v03-pc/khronos.json) | 94 GLB- und glTF-Dateien ohne Fehler oder Warnungen. Eine weitere [GLB mit einer Million Dreiecken](../benchmarks/v03-pc/million.json) bestand die Prüfung. Das Überschreiten der Grenze erhielt diese Datei. |
| Blender-Import | Acht neue GLBs mit 23 geschlossenen Hüllen sowie die [sechs Beispiele aus 0.2b](../benchmarks/v03-pc/roundtrip-v02b.json). Bei den neuen Hüllen höchstens 3,57 × 10⁻⁷ relative Volumenabweichung. |
| Frühere Vergleichsaufgaben | Alle 188 Teile in [16 Grundfällen](../benchmarks/v03-pc/verify-base.json), [acht Varianten](../benchmarks/v03-pc/verify-variants.json) und dem [Handwagen](../benchmarks/v03-pc/verify-wagon.json) bestanden den Vergleich. |
| Rust und Werkzeugprüfung | Je 160 erfolgreiche Engine-Tests in Debug und Release mit Rust 1.85.0 und 1.100.1. Je 13 erfolgreiche Tests des separaten Messwerkzeugs in Debug und Release mit Stable. Format, Clippy und Rustdoc bestanden. |

Die Versionsprobe vergleicht Exitcode, Antwort und Datei. Bei glTF werden die Generatorversion sowie bei GLB die davon abhängige Auffüllung und die beiden Längenfelder normalisiert. OBJ, STL und die binären Nutzdaten der GLB bleiben bytegenau im Vergleich. Die Prüfsummen in [environment.json](../benchmarks/v03-pc/environment.json) gehören zum Messbuild. Ein anderer Buildpfad kann die Prüfsumme der EXE ändern.

## Grenzen

- `--plan` prüft statische Kosten, Typen und Verweise. Ein gültiger Plan kann bei der geometrischen Konstruktion oder durch zu grobe Zielpräzision scheitern.
- Eine Vereinigung mit reinem Kanten- oder Punktkontakt bleibt nur zur Inspektion verfügbar. Fasen setzen gerade konvexe Kanten mit geeigneten Endflächen voraus. Der Kernel kann uneindeutige oder zu aufwendige Fälle mit einer Diagnose beenden.
- Rohnetze, Reparaturprotokolle und die bisherige Kurzform bleiben unterstützt. Für Materialien, UVs und eine eigenständige Bildausgabe gilt die [Roadmap](roadmap.md).
- [Reproduktionsbefehle](benchmarks.md) und [Architektur](architektur.md) beschreiben die Verfahren. Dieser Durchlauf prüft Windows x64. Es gab keinen neuen Cloud-Lauf für 0.3.
