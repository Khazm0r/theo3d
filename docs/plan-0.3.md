# Theo 0.3 · Sprache und verkettete Modellierung

Ausgangspunkt ist der lokale Stand `0.2b`. Die vorherige ausführbare Datei und die Testdaten aus 0.2 bleiben für die Gegenprobe erhalten. Diese Liste legt vor dem Implementieren fest, was gemessen wird.

## Vertrag

1. Ein Prüfkörper bleibt eine geschlossene, orientierte Hülle. Eine Operation darf eine leere Menge, mehrere getrennte Komponenten oder Körper mit Hohlräumen ergeben. Diese Ergebnisse lassen sich erneut schneiden, voneinander abziehen, vereinigen und transformieren. Punkt- und Kantenkontakte bleiben ausschließlich zur Inspektion. Herkunft bezeichnet die unmittelbar vorherigen, nach Außenhülle und deren Löchern geordneten Flächen.
2. Gerade konvexe Kanten mit ebenen, senkrechten Enden erhalten wahlweise zwei verschiedene Rücksprünge. Bei Innenwinkel α sind abgetragene Querschnittsfläche und Volumen `a b sin(α) / 2` und `L a b sin(α) / 2`. Beide Seiten bekommen eine lokale Grenzprüfung. Die bisherige Syntax behält ihre 90°-Regel.
3. Der Vorspann `v3;` wählt die neue Sprache. Unmarkierte Kurzprogramme und JSON v1 behalten ihren Vertrag. Ausdrücke sind rein, Bindungen unveränderlich, die letzte Anweisung ergibt einen Körper oder eine Liste von Instanzen. Längen, Winkel, Skalare, Vektoren und Körper bleiben unterscheidbar. Schleifen haben eine statische Obergrenze. Es gibt keinen Datei-, Prozess- oder Netzwerkaufruf in der Sprache.
4. DSL und ein streng geprüftes JSON-v3-Format verwenden denselben geordneten Graphen. Ein Plan lässt sich ohne Tessellierung ausgeben und wieder einlesen. Nur erreichbare Knoten benötigen Geometrie, mehrfach benutzte Zwischenergebnisse werden geteilt. Größen und statische Fehler vor der ersten Geometrieoperation prüfen, tatsächliche Kosten zusätzlich während der Ausführung begrenzen.
5. Textfehler tragen UTF-8-Bytegrenzen sowie Zeile und Spalte. Die Signaturen der Kurzreferenz und die Behandlung von Argumentnamen und Standardwerten müssen übereinstimmen. Fehlgeschlagene Anfragen ändern weder eine Zieldatei noch den letzten erfolgreichen Sitzungsstand.

## Unabhängige Sollwerte

Alle Abmessungen in Metern. Mittelpunkte liegen ohne Angabe im Ursprung. Volumina für rotationssymmetrische Formen verwenden die tatsächlichen regelmäßigen Vielecke.

| Fall | Eingabe | Erwartung |
| --- | --- | --- |
| zwei Hohlräume | Würfel 8 minus zwei Würfel 2 bei x = ±2 | V = 496, A = 432, eine Komponente, zwei Hohlräume |
| Insel | Würfel 10 minus Würfel 8, vereinigt mit Würfel 6 minus Würfel 4 | V = 640, zwei Komponenten mit je einem Hohlraum |
| geöffnete Kammer | Würfel 6 minus Würfel 4, dann Quader 2×2×4 bei z = 3 abziehen | V = 148, eine Hülle ohne Hohlraum |
| Brücke | zwei Würfel 2 bei x = ±2 mit Quader 2×2×2 verbinden | V = 24, A = 56, eine Hülle |
| Rückkehr aus leer | A minus A, dann B vereinigen | genau B |
| Lochreihe | Platte 12×6×1 minus vier achteckige Durchgangslöcher R = 0,5 bei x = −4,5 / −1,5 / 1,5 / 4,5 | V = 72 − 2√2, Geschlecht 4 |
| asymmetrische Fase | Würfel 2, Rücksprünge 0,25 und 0,5 | V = 7,875, A = 24 − 2(0,75 − √0,3125) − 0,125 |
| Sechskant | reguläres Sechseck R = 1, Höhe 2, eine Längskante, Rücksprünge 0,25 und 0,5 | V = 3√3 − √3/16 |

## Abnahme

* Frühere Testfälle und alte Programme gegen die gesicherte Version prüfen. Bei glTF ausschließlich eine geänderte Versionsangabe im Generator erlauben.
* Verschachtelte Mengen gegen analytische Werte und eine unabhängige Zellzerlegung prüfen, einschließlich Reihenfolgewechsel, Spiegelungen, sehr kleiner Abstände und Leerfällen. Neu gefundene Fehler als kleine Regressionstests bewahren.
* Kurz- und Langform, kompakte JSON-Aufträge, ausführbare Referenzen und Sitzungsänderungen vergleichen. Feste Diagnosebeispiele, strukturierte und zufällige Parser-Eingaben, ungültige Verweise und harte Grenzen prüfen.
* Eigene Aufgaben mit `o200k_base` messen. Skript-, Antwort- und Korrekturkosten getrennt ausweisen. Vorgegebene Fehlereingaben erlauben keine Aussage über die Erfolgsrate eines Agenten.
* Rust 1.85 und Stable nativ in Debug und Release testen. Exporte mit Khronos und durch Import in Blender prüfen. Messdaten und reproduzierbare Kommandos zusammen ablegen.
