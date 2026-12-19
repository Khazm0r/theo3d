# Vorab festgelegte Prüfung für Theo 0.5

Basis ist Theo 0.4.0. Der Versionsschritt soll einen lokalen Auftrag messen, erlaubte Stellgrößen ändern und ein geprüftes Ergebnis mit übrig gebliebenen Abweichungen liefern. Die bisherige Kommandozeile muss weiter funktionieren.

## Regeln vor dem ersten Versuch

1. Ein Auftrag in Version 1 legt Ausgangstext, Ziele, optionale Ansichten und Budgets fest. Verändern darf Theo nur ausdrücklich bezeichnete numerische v3-Bindungen, nur im angegebenen Raster und mit unveränderter Einheit. Der Ausgangstext und alle anderen Zeichen bleiben erhalten. Geometrieziele verwenden Meter, Bildziele feste Kameras ohne automatisches Einpassen.
2. Jedes Ergebnis durchläuft die Geometrie- und GLB-Präzisionsprüfung. Offene Ziele liefern Soll, Ist, Teile, mögliche Stellgrößen und bei Bedarf den Bildbereich. Fehler des Kerns behalten ihre Fundstelle. Die Suche darf weder hart bestandene Bedingungen aufgeben noch eine offene Abweichung vergrößern. Zusammengehörige Änderungen dürfen gemeinsam geprüft werden. Einen ungültigen Anfang darf der erste gültige Kandidat ersetzen.
3. Prüfbare Abbrüche für Zeit, Änderungszahl, Tokenobergrenze, fehlende Befugnisse und Stagnation. Auch verworfene Versuche kosten Budget. Die Erstmessung und ein klar gekennzeichneter, vorab begrenzter Abschluss bleiben möglich. Der Lauf darf keine Verschlechterung als neuen Stand speichern. Ausgabe einer unfertigen Lösung nur auf ausdrücklichen Wunsch. Bei Wiederaufnahme dürfen Änderungen von Auftrag, Programm oder Protokoll die Prüfung nicht umgehen.
4. Eine festgehaltene Folge von Differenzen muss ohne Zeitgrenze dieselben Entscheidungen und Artefakte wie ein ununterbrochener Lauf liefern. Regeln für Budget, kompakte Übertragung, tatsächliche Tokenmessung und Aufwand der Wiederaufnahme dokumentieren. Lokale Bilder zur numerischen Auswertung von Bildern unterscheiden, die an ein Sprachmodell gesendet werden.
5. Die bisherigen Fehler-, Migrations-, Geometrie- und Bildprüfungen, die Beispiele der Theo-Anleitung und neue missbräuchliche oder beschädigte Eingaben laufen gegen das echte Programm. Der optionale Prozessadapter darf keine vom Auftrag bestimmten Dateipfade oder Fremdprogramme ausführen.

## Verdeckte Parameter

Der [Generator](../tools/measure/freeze_v05.py) hat vor der ersten Änderung am Modellierer eine Datei mit der SHA-256-Summe `d8a82adb216170bb1cadad507347175d45108fdd3c32bf714e60489d2fbb7170` erzeugt. Zufallswert, Aufträge und analytische Sollwerte bleiben bis zum ersten vollständigen Kandidaten ungeöffnet. Danach werden sie zusammen mit dem ersten Ergebnis archiviert. Die Aufgabentypen sind vom Entwickler festgelegt. Verdeckt sind die gezogenen Parameter, es handelt sich um keinen unabhängigen externen Wettbewerb.

| Teilmenge | Anzahl | Erfolg |
| --- | ---: | --- |
| Korrektur | 60 | 10 Familien mit je 6 Varianten. Alle Ziele erfüllt, erlaubte Werte entsprechen der separaten Erwartung. Auch den Erfolg mit genau dem ersten Änderungsvorschlag berichten. |
| Bereits richtig | 12 | Keine Änderung, bytegleicher Quelltext und Erfolg bei der Erstmessung. |
| Geplanter Abbruch | 24 | Keine Erfolgsmeldung, passende Diagnose und bestmöglicher erwarteter Stand. Bei unerreichbarem Ziel die beste erreichbare Grenze. |

Jeder Fall zählt. Angestrebt werden alle Kontrollen und Abbrüche sowie mindestens 90 % gelöste Korrekturen innerhalb des vorgesehenen Budgets. Nachträgliche Verbesserungen erscheinen separat. Eine mit dem Ergebnis versorgte Wiederholung gilt nicht als neuer Blindtest. Entwicklungsfälle verwenden andere Modelle oder Daten.

## Vergleichbarkeit

* Frühere Blender-Kontrollen und Tokenmessungen einschließlich unveränderter Auflösung, Werkzeugantworten und Fehler wiederholen. Skill, Referenz, Aufträge, Werkzeugbeschreibung, Antworten, Änderungsversuche und tatsächliche Bildübertragung getrennt ausweisen. Maßstab bleibt `o200k_base` im getrennten Messwerkzeug. Keinen Kostenvorteil eines freien KI-Agenten aus einer programmierten Suche ableiten.
* 0.4 und 0.5 lokal auf derselben Maschine interleavt mit denselben Programmen über `-i` prüfen. Aufbau und Aufbau mit GLB getrennt messen. Obligatorisch sind der Handwagen aus dem Film, eine kleine Kontrolle, eine Gruppe mit vielen Teilen und eine komplexe Einzelgeometrie. Vor jeder Optimierung die Kosten nach Größenklasse feststellen. Geänderte Exportbytes, Fehlerreihenfolge oder gelockerte Prüfung schließen eine Beschleunigung aus. Parallelisierung nur bei gemessenem Nutzen und in fester Ergebnisreihenfolge einsetzen.
* Alle Ergebnisse bleiben lokal. Keine Änderungen an Spielständen, Spielbetrieb oder globaler MCP-Konfiguration.
