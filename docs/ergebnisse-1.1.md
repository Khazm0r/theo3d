# Theo3D 1.1.0 · Lokale Abnahme

**Die wichtigsten Neuerungen sind an der Gezeitenlaterne zu sehen.** Der Griff folgt einer räumlichen Kurve, das Glas verbindet mehrere Querschnitte, die Dachkante entsteht durch Drehung eines Profils. Ein gerichteter Lichtkegel beleuchtet die Patina und die Flamme ist durch die gekrümmte Glaswand sichtbar. Das Modell besteht aus 153 Teilen mit 63.988 Dreiecken.

[Modell](../examples/tide-lantern.json) · [Licht und Materialien](../examples/looks/tide-lantern.json) · [Bild in Originalgröße](atelier/tide-lantern.png) · [Anleitung](profiles.md) · [Testprotokoll](../benchmarks/v11-pc/release.json)

## Was schneller geworden ist

Der Weltbefehl baut geeignete Vorlagen parallel auf. Wenn die Ansicht alle Instanzen in der höchsten Detailstufe enthält, übernimmt Theo die vollständige Ausgabe für diese Ansicht. Beide Dateien bleiben unabhängig. Bei weniger Instanzen oder anderen Detailstufen erzeugt Theo die Ansicht getrennt.

Die [Testszene](../tools/measure/check_v11_world.py) enthält 36 verschiedene Stapel von jeweils 20 keramischen Ringen um einen Metallkern. Vier Exemplare je Vorlage ergeben 144 Instanzen mit 1.133.568 Dreiecken. Davon sind 283.392 gespeichert. Die Ansicht enthält alle Instanzen der Welt. Die hier verwendete Option `THEO_JOBS` betrifft den Aufbau. Für die beleuchtete Vorschau mit 320 × 180 Pixeln und vier Samples stehen in allen Varianten 32 Renderthreads zur Verfügung.

| Lokale CLI | Aufbau und Export | Mit beiden Vorschauen |
| --- | ---: | ---: |
| 1.0.0, bis zu 32 Threads | 298,30 ms | 417,30 ms |
| 1.1.0, bis zu 32 Threads | 117,02 ms | 175,48 ms |
| 1.1.0, ein Thread beim Aufbau | 715,06 ms | 779,92 ms |

[Einzelwerte und Parameter](../benchmarks/v11-pc/world.json). Jede Zelle ist der Median aus neun Aufrufen mit einem jeweils frischen Zielordner nach zwei Aufwärmrunden. Die Varianten liefen abwechselnd und einzeln. Die Uhr umfasst Prozessstart, Lesen, Berechnung und Ausgabe. Die Prüfung der geschriebenen Dateien läuft danach. Der Rechner hatte einen Ryzen 9 7950X mit 32 logischen Prozessoren unter Windows x64.

Beim parallelen Export der Testszene sinkt der Zeitbedarf um 60,8 %. Mit den beiden Bildern sind es 57,9 %. Der erste Renderdurchgang allein dauert jeweils rund 57 ms. Die Verbesserung ergibt sich aus der Aufteilung der Vorlagen und der entfallenen zweiten Bildberechnung. Gemessen wurde ein einzelner Anwendungsfall ohne Sichtbarkeitswechsel, Vereinfachung oder Atlas. Bei kleinen Aufträgen oder vielen Detailstufen kann der Unterschied deutlich kleiner ausfallen.

Der Test vergleicht den JSON-Teil der GLBs ohne die Versionskennung des Erzeugers und den vollständigen binären Teil. Alle Varianten stimmen überein. Das gilt auch für jedes Byte der PNG-Ausgaben.

## Funktionen und Grenzen

* `sweep`, `loft` und `lathe` stehen in der Modellbeschreibung v1 zur Verfügung. Größenlimits, Orientierung und die üblichen Hüllenprüfungen gelten auch für Profilkörper. Der Editorgraph v3 hat dafür noch keine passenden Operationen. Grundkörper und bisherige Kurzprogramme bleiben verwendbar.
* `detail` berechnet Stein, Rinde, Oxid, Wellen und Gewebe direkt im Raum. Der Schattierungsverlauf ändert sich, die Geometrie bleibt gleich. Die Materialtests prüfen unter anderem Reproduzierbarkeit, Normalen und maskierte Geometrie.
* Die Lichttests decken Eintritt und Austritt, totale Reflexion, Absorption, gefärbte Schatten, verdeckte Strahlen und den Abbruch am ersten Hindernis ab. Das Modell verfolgt jeweils ein Medium. Bei verschachtelten Flüssigkeiten und Gläsern ist Vorsicht geboten. Schatten durch transparente Flächen verwenden eine gerade Verbindung zur Quelle. Kaustiken und eine Simulation von Wasserbewegungen fehlen.
* Glasparameter, Emission und Spotlichter werden für die passenden Exportwege über optionale glTF-Erweiterungen beschrieben. Die feinen Materialstrukturen, weiche Lichtquellen, Streuung in der Luft und der Schein an hellen Stellen entstehen erst bei der Bildberechnung in Theo. Für eine spätere Änderung die Welt oder das Modell zusammen mit der Lichtdatei aufbewahren.

## Prüfungen

* Rust 1.100.1 und die Mindestversion 1.85.0 bestehen jeweils 294 Tests im Debug- und Release-Profil. Der separate Messcode wurde mit Rust 1.100.1 geprüft, jeweils 13 Tests pro Profil. Formatierung, Clippy und Dokumentationsbau wurden ebenfalls geprüft. Diese Ergebnisse gelten für Windows x64. Die CI-Aufträge für Linux und macOS wurden hier nicht ausgeführt.
* Die [Rückwärtsprüfung](../benchmarks/v11-pc/migration.json) vergleicht 684 Aufträge mit 1.0.0. Beide Versionen akzeptieren dieselben 644 Exporte und lehnen dieselben 40 ab. Zusätzlich stimmen 32 Ausgaben mit Material oder Bildpass überein. Drei gespeicherte Sitzungen, 96 Aufgaben für den Agenten und der lokale MCP-Test bestehen weiterhin. Die Aufgaben sind bekannte Regressionstests.
* Die Handbuchprüfung umfasst 39 Befehle und Aufträge. Die Schemaprüfung akzeptiert 62 gültige Fälle und lehnt 29 absichtlich ungültige ab. Über 112 gemeinsame Kanten von 64 Geländekacheln bleibt die Nahtprüfung ohne Abweichung.
* Der Khronos-Prüfer 2.0.0-dev.3.10 untersucht 294 GLB- und glTF-Ausgaben, einschließlich wiederholter Modelle. Es gibt keine Fehler oder Warnungen. 630 Hinweise der Art `UNUSED_MESH_TANGENT` betreffen Oberflächen mit Tangenten ohne verwendende Normalentextur. Auch die beiden Grenzfälle mit je einer Million Dreiecken sind gültig. Ein zu großer Folgeauftrag lässt die vorhandene Ausgabe unverändert.
* Blender 5.3.0 und ein lokaler Godot-4.8-Build laden jeweils alle 153 Netze der Laterne mit 63.988 Dreiecken, acht Materialien, fünf Leuchten und einer Kamera. Der Spieleexport überlässt die Beleuchtung der Zielumgebung. Die Überprüfung der importierten Struktur kann keine identischen Bilder in den einzelnen Anzeigeprogrammen garantieren.

## Wiederholung

[Allgemeine Prüfschritte](../CONTRIBUTING.md) · [Vorgängerversion 1.0](ergebnisse-1.0.md)

Für die Zeitmessung und die Rückwärtsprüfung werden zwei lokal gebaute Release-Versionen benötigt. Die beiden Programmnamen in den Befehlen stehen für Pfade zu den jeweiligen ausführbaren Dateien. Die Messskripte verwenden die Python-Standardbibliothek und schreiben JSON auf die Standardausgabe.

```sh
python -B tools/measure/check_v11_world.py theo-1.0 theo-1.1 --jobs 32
python -B tools/measure/check_v05_migration.py ./theo-1.0 ./theo-1.1 --versions 1.0.0 1.1.0
```
