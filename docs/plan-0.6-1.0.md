# Theo3D · Prüfplan für 0.6 bis 1.0

Ausgangspunkt ist die getestete Version 0.5.0. Dieser Plan beschreibt die Annahmekriterien vor der ersten Änderung. Die ursprüngliche Roadmap nennt eine Reihenfolge ab 0.6. Die folgende Aufteilung setzt diese in fünf konkret prüfbare Schritte um.

## 0.6 · Spielfertige Geometrie

* Native Eingabe beibehalten. Das bestehende `--max-tris` bleibt eine harte Vorprüfung. Ein eigener Spiele-Export erzeugt eine vollständige Stufe und aufsteigend weiter entfernte, einfachere Varianten mit eigenen Obergrenzen. Mindestens drei Referenzrichtungen und eine schräge Ansicht bei gleicher Kamera vergleichen. Dreiecke, tatsächliche Dateigröße, wiederverwendete Geometrie, Material- und Teilezuordnung, Topologie, Maße, Volumenänderung und Silhouettenfehler ausweisen.
* Den 106-teiligen Handwagen mit 7.524 Dreiecken auf höchstens 5.000 und 2.000 bringen. Alle Teile behalten. Bei 2.000 soll die Abweichung der Silhouette in keiner von vier orthografischen Ansichten 8 % der Vereinigungsfläche übersteigen. Gegenproben mit Kugel, Loch, getrennten Teilen, unlösbarem Budget, dünnen Strukturen, Hohlraum, geschützten Teilen und falscher Eingabe. Fehler und bereits vorhandene Verzeichnisse dürfen keine abgebrochene Ausgabe als fertiges Modell hinterlassen.
* Unabhängige Netzprüfung nach der Reduktion und nach f32-Rundung. Entstandene ungenutzte Punkte entfernen und nur gültige, geschlossene Netze übernehmen. Keine heimliche Reparatur der Eingabe. Kollisionskörper als einfache konservative Näherung ausgeben. Mehrere identische Teile sollen Geometrie teilen können. Einen echten Import, Abstandswechsel und Kollisionsformen in einem separaten Godot-4-Testprojekt prüfen.
* Vereinfachung gegen einen tatsächlich ausgeführten Blender-Vergleich messen. Unterschiedliche Zieltreue und Ergebnisqualität benennen. Kaltstart separat behandeln. Zeitvergleiche dürfen keinen allgemeinen Leistungsvorsprung unterstellen.

## 0.7 · Oberflächen für den Export

* UV-Inseln aus der Geometrie ableiten, trennen und mit Rand innerhalb des Atlas anordnen. Belegung, Überschneidungen, degenerierte Texturkoordinaten, Normalen und Tangenten einschließlich Händigkeit nach dem Export prüfen. Bestehende prozedurale Materialien samt Farben erhalten. Zahl der Bilder und der gespeicherten Attribute messen. Kein unbemerkter Qualitätsverlust bei zu kleinem Atlas.
* Kontrollfälle mit Textur, Vollfarbe, Spiegelung, Kanten, Rundungen, gemeinsam genutzten Teilen und mehreren Detailstufen. GlTF-Validator und externer Import für reale Dateien.

## 0.8 · Prozedurale Bauteile

* Aus einem Seed reproduzierbare unterschiedliche Vegetation, kachelbares Gelände und kombinierbare Gebäudemodule mit überprüfbaren Anschlussmaßen erzeugen. Das Ergebnis muss als normales Theo-Modell weiterzuverarbeiten sein. Beispiele, ungültige Bereiche und Obergrenzen prüfen.
* Beide Richtungen von Kachelgrenzen einschließlich negativer Gitterkoordinaten prüfen. Unterschiedliche Seeds müssen sichtbare Variation erzeugen. Anschlüsse trotz Variation beibehalten. Tiling, Höhen und Schutz der Ränder unter Vereinfachung testen.

## 0.9 · Größere Szenen

* Prototypen innerhalb einer Szene wiederverwenden, platzieren, zusammenhängende Abschnitte unterteilen und für die Entfernung passende Ausgaben erstellen. Speicher, Datenmenge und sichtbare Geometrie getrennt messen. Prüfen, ob Größen- und Aufwandsschranken vor teurer Arbeit greifen. Laufende Anordnung und Export sollten mit mehr als 256 platzierten Objekten funktionieren.
* Getrennte Kontrollen für Wiederholungen, transformierte Objekte, Materialgrenzen, ungültige Verweise und deterministische Reihenfolge. Tatsächlicher Import und Laufzeitprüfung im separaten Godot-Projekt.

## 1.0 · Stabile lokale Schnittstelle und Quellstand

* Bedienungsvertrag mit versionierten Ausgaben, Fehlermeldungen, Grenzen und vollständigem Beispiel. Beispiele aus der Dokumentation als echte Befehle ausführen. Verträglichkeit der bisherigen Formate, Diagnosen, Bildausgabe, Agenten und Messwerkzeuge gegen 0.5 prüfen. Sprach- und Aufwandsergebnisse einschließlich unbequemer Fälle offenlegen.
* Neuaufbau mit festgeschriebenen Abhängigkeiten, Tests in Debug und Release, Mindestversion von Rust, Formatierung, Clippy, API-Dokumentation, Khronos-Validierung, Import in Blender und Test in Godot. Die 96 inzwischen bekannten Agentenfälle bleiben Kontrollen. Funktionskosten und Bildqualität getrennt messen.
* Zwei lokale Quellstände mit getrennter Historie. Interne Informationen und lokale Pfade dürfen nicht in den öffentlichen Quellstand gelangen. Keine automatische Veröffentlichung, kein Windows-Archiv. Plattformen ohne ausgeführten Test als ungeprüft kennzeichnen.
