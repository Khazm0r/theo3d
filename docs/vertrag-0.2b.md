# Ergebnisvertrag für 0.2b

Der Bezugspunkt sind zwei bereits geprüfte `Solid`-Werte A und B und die [zwölf Eingabepaare aus 0.2a](../tests/fixtures/v02.json). Die gespeicherten Koordinaten definieren die Oberflächen. Keine Abstandstoleranz darf einen Spalt schließen, doppelte Innenflächen stehen lassen oder eine Wand verdicken. Das Ergebnis wird für jede Operation neu bestimmt. Beide Eingaben bleiben unverändert.

## Lage der Eingaben

| Kontakt | Bedingung |
|---|---|
| `identical` | Gleiche begrenzte Menge, auch bei anderer Dreiecksfolge oder anderer Diagonale |
| `disjoint` | Getrennte Körper ohne gemeinsamen Randpunkt |
| `inside` | B liegt vollständig und ohne Randkontakt im Inneren von A |
| `around` | A liegt vollständig und ohne Randkontakt im Inneren von B |
| `point` | Nur isolierte gemeinsame Punkte |
| `edge` | Linienkontakt ohne gemeinsame Fläche und ohne gemeinsames Inneres |
| `face` | Gemeinsames Stück einer Fläche, entgegengesetzte Normalen und kein gemeinsames Inneres |
| `overlap` | Sonstige Überschneidung der Innenräume, auch Einschluss mit Berührung |

## Bedeutung der Operationen

Vereinigung, Schnitt und Differenz bilden jeweils den Abschluss des Inneren der jeweiligen Menge. Ein isolierter Punkt, eine Linie und eine offene Kontaktfläche sind kein Volumenergebnis. Der Schnitt zweier Körper mit reinem Randkontakt ist leer. Die Differenz ist dann A. Bei der Vereinigung verschwindet eine von beiden Seiten mit Material belegte Fläche vollständig. Eine teilweise belegte Fläche wird entlang ihrer Deckungsgrenze geteilt.

Auf dem offenen Inneren jedes erzeugten Flächenstücks gilt die folgende Auswahl. Gleichgerichtete und entgegengesetzte Flächen bezeichnen deckungsgleiche Teilstücke der beiden Ränder.

| Lage eines Stücks zum anderen Körper | Vereinigung | Schnitt | A minus B |
|---|---|---|---|
| außen | übernehmen | verwerfen | nur A |
| innen | verwerfen | übernehmen | nur B mit umgekehrter Orientierung |
| gleichgerichtet | nur A | nur A | verwerfen |
| entgegengesetzt | verwerfen | verwerfen | nur A |

## Mögliche Ergebnisse

| Art | Abnahme |
|---|---|
| `empty` | Keine Hülle, Volumen und Oberfläche null, keine Box, kein Export als Körper |
| `single` | Eine zusammenhängende Außenhülle, auch mit Durchbruch |
| `separate` | Mehrere getrennte Materialkomponenten |
| `cavity` | Mindestens eine nach innen gerichtete Hohlraumgrenze |
| `touching` | Die Vereinigung bei reiner Punkt- oder Kantenberührung bewahrt beide geprüften Hüllen getrennt. Das Volumen ist messbar. Ein Export als regulärer Körper wird abgelehnt. |

Eine Materialkomponente hat eine Außenhülle und null oder mehr innere Hüllen. Jede Hülle bleibt für sich ein geschlossener, geprüfter, nach außen gewickelter `Solid`. Die Rolle im Ergebnis legt die Orientierung an der Materialgrenze fest. Für Hohlräume ist diese beim Schreiben umzukehren. Das Materialvolumen zieht die Innenvolumina ab. Die Randfläche zählt Außen- und Innenflächen positiv. Ein Durchbruch erhöht das Geschlecht der betreffenden Hülle. Ein Hohlraum ergibt eine weitere Hülle. Für jede Ergebnisfläche bleibt ihre Herkunft aus A oder B nachvollziehbar.

## Prüfbedingungen

- Die unabhängigen analytischen Sollwerte aus 0.2a bleiben unverändert. Prüfen von Volumen, äußerer und gesamter Randfläche, Komponenten, Hüllen, Wicklung, Geschlecht, Kontaktart und Wandstärke. Die relativen Fehlerschranken beziehen sich immer auf die tatsächliche Zielgröße. Null ist ein eigener Fall.
- Für reguläre Ergebnisse gelten die bisherigen Prüfungen für einzelne Hüllen sowie die Prüfung auf unzulässige Berührungen zwischen den Hüllen. Eine nicht darstellbare Geometrie, eine zusammengefallene Kante oder ein überschrittenes Arbeitsbudget erzeugt einen Fehler. Vor einem f32-Export erneut prüfen. Eine fehlgeschlagene Ausgabe erhält die alte Datei.
- Quader unter Achswechsel, Spiegelung, Umtriangulierung und Zweierpotenz-Skalierung prüfen. Die Summenidentität für Vereinigung und Schnitt, die Tauschbarkeit beider und die Richtung der Differenz ergänzen die Einzelwerte.
- Die erste Fase gilt einer echten geraden konvexen 90°-Kante mit freien Enden. Bei Länge L und beidseitigem Rücksprung w beträgt der Materialverlust L·w²/2. Kein automatischer Eingriff an ebenen Diagonalen. Zu große oder nicht darstellbare Breiten am betroffenen Ort melden. Nur nach vollständiger Prüfung einen neuen Körper zurückgeben.
