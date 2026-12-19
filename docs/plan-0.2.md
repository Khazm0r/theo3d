# Theo 0.2 · Zwei überprüfbare Schritte

Der nachfolgende Plan hält die ursprünglichen Ziele und Referenzwerte fest. Die spätere Umsetzung ist im [Ergebnisvertrag](vertrag-0.2b.md) und im [PC-Bericht](ergebnisse-0.2b.md) dokumentiert.

**Entscheidung vom 19. Dezember 2026, ausgehend von Theo 0.1.0, Commit `2ded7cf`**

Ein geschlossener Körper und eine Bearbeitung haben verschiedene Aufgaben. Ein `Solid` belegt die letzte erfolgreiche Prüfung. Im Editor lassen sich Nachbarschaften und Herkunft verfolgen. Erst nach erneuter Prüfung darf der nächste `Solid` zum Export gelangen. Ein Agent kann dadurch einen abgewiesenen Schritt korrigieren, ohne das letzte gültige Ergebnis zu verlieren.

## Was an der Empfehlung für Theo wichtig ist

Im bisherigen Plan gab es schon Halbkanten in 0.2a und Boolesche Operationen in 0.2b. Die Reparatur war erst für 0.2c vorgesehen. Sie gehört an den Anfang. Ebenso sollten wir schon vor der ersten Schnittkonstruktion festhalten, was bei einer gemeinsamen Fläche, einer dünnen Überlappung oder einem echten Spalt gelten soll. Die bisherigen Vorschläge zu Profilen, Extrusion, Instanzen, Solidify und Subdivision bleiben getrennte Folgeaufgaben.

Der heutige Code kennt bereits gerichtete Dreieckskanten. `crates/geom/src/topology.rs` gruppiert sie paarweise und läuft um die Eckpunkte. Er verbraucht dabei die Nachbarschaftstabelle. `validate.rs` prüft zusätzlich Positionen, Flächen, Orientierung und Volumen. `spatial.rs` und `contact.rs` suchen Selbstkontakte. Das kann man weiterverwenden. Ein zuverlässiger Vorzeichentest für einen Schnitt liefert allein noch keinen gemeinsamen Schnittpunkt für zwei Oberflächen.

## 0.2a · Editierbare Dreieckstopologie und ausdrückliche Reparatur

1. **Nur bei Bedarf in den Editor wechseln.** Jede gerichtete Kante hat eine Gegenkante, eine Folge- und eine Vorgängerkante. Die drei Kanten eines Dreiecks schließen sich. Um jeden Eckpunkt gibt es genau einen vollständigen Umlauf. Unveränderte Modelle behalten die Reihenfolge der Punkte und Dreiecke.
2. **Eine echte Änderung prüfen.** Eine geteilte Innenkante muss beide angrenzenden Dreiecke konsistent aufteilen. Bei einer Teilung kommen ein Punkt, drei ungerichtete Kanten und zwei Dreiecke hinzu. Euler-Charakteristik und Geschlecht bleiben gleich. Die Herkunft neuer Flächen bleibt abfragbar. Eine ungültige Änderung lässt das letzte geprüfte Modell unberührt.
3. **Reparatur vor dem Editor begrenzen.** Eine beschädigte Eingabe kann noch keine gültige Halbkantenstruktur voraussetzen. Erlaubte Eingriffe explizit auswählen. Keine automatische Verschweißung naher Punkte, keine Verschiebung von Wänden und kein stilles Füllen von Löchern. Änderungen mit Eingabeindizes dokumentieren. Volumenänderungen nur bei sinnvoller Ausgangsgröße angeben.
4. **Prüfen und messen.** Jedes Ergebnis durchläuft die bestehende geometrische und topologische Prüfung. Reparatur zweimal anwenden, beim zweiten Mal muss die Änderungsliste leer sein. Kosten für normalen Aufbau, Editor und Reparatur getrennt messen. Der Standardaufruf bleibt kurz. Details sind gezielt abrufbar.

## 0.2b · Boolesche Operationen und Fasen

Gemeinsame Schnittpunkte und Schnittlinien auf beiden Operanden konsistent konstruieren. Koplanare Überdeckungen zweidimensional zerlegen. Innen, außen und Rand klassifizieren. Ergebnisflächen mit Herkunft versehen. Zwischen leerer Menge, einem Körper, mehreren getrennten Komponenten, einer Hülle mit Hohlraum und einem nicht darstellbaren Kontakt unterscheiden. Bei `A − B` wechseln übernommene Innenflächen von B die Orientierung.

Eine Fase braucht eine geometrische Kante. Die Diagonale zweier Dreiecke einer ebenen Fläche ist für die Topologie wichtig und darf bei der automatischen Auswahl keine Fase erhalten. Angeforderte Breite gegen Wandstärke und Nachbarflächen prüfen. Eine zu breite Fase muss einen lokalisierbaren Fehler liefern. Den Grenzwert nur ausgeben, wenn er verlässlich bestimmt wurde.

## Gemeinsame, vorab festgelegte Fälle

Die folgende Tabelle beschreibt Sollwerte. Sie ist kein Nachweis implementierter Boolescher Operationen. Die Standardwürfel haben Seitenlänge 2 m. A liegt mittig im Ursprung. Wenn nichts anderes angegeben ist, wird B um den genannten Vektor versetzt. Es gilt `δ = 2⁻³⁰ m`. Alle Zahlen der Ausgangskoordinaten sind in binärer doppelter Genauigkeit exakt darstellbar. Volumina in m³. Betrachtet werden regularisierte Volumenkörper, bei denen ein reiner Randkontakt kein eigenes Schnittvolumen ergibt.

| Fall | Eingabe B | Vereinigung | Schnitt | A minus B | Besonderheit |
| --- | --- | ---: | ---: | ---: | --- |
| Identisch | (0,0,0) | 8 | 8 | 0 | Leeres Differenzergebnis |
| Koplanare Teilüberdeckung | (1,0,0) | 12 | 4 | 4 | Keine doppelte Außenhaut |
| Gemeinsame Fläche | (2,0,0) | 16 | 0 | 8 | Innenfläche entfällt bei Vereinigung |
| Kleiner Spalt | (2+δ,0,0) | 16 | 0 | 8 | Zwei getrennte Körper |
| Dünner Schnitt | (2−δ,0,0) | 16−4δ | 4δ | 8−4δ | Dünne Schicht bleibt erhalten |
| Gemeinsame Kante | (2,2,0) | 16 | 0 | 8 | Keine einzelne mannigfaltige Vereinigung |
| Gemeinsamer Punkt | (2,2,2) | 16 | 0 | 8 | Keine einzelne mannigfaltige Vereinigung |
| Verschachtelung | zentrierter Würfel der Seite 1 | 8 | 1 | 7 | Innenhülle bei Differenz |
| Dünne Restwand | (δ,0,0) | 8+4δ | 8−4δ | 4δ | Fase kleiner als Wandstärke erproben |
| Teilweiser Flächenkontakt | (2,1,0) | 16 | 0 | 8 | Nur die Hälfte der beiden Kontaktflächen entfällt |
| Trennschnitt | zentrierter Quader 1 × 4 × 4 | 20 | 4 | 4 | Differenz liefert zwei Komponenten |
| Durchbruch | zentrierter Quader 1 × 1 × 4 | 10 | 2 | 6 | Differenz hat Geschlecht 1 |

Die [maschinell lesbare Tabelle](../tests/fixtures/v02.json) enthält jeweils die Maße und den Mittelpunkt von B. `volumes` folgt der Spaltenfolge Vereinigung, Schnitt, Differenz. `contact` benennt die Lage der Körper. `difference` benennt die erwartete Form der Differenz. Ein regulärer Kontaktfall und ein Spalt können dieselben Volumina und unterschiedliche Oberflächen haben.

Für jeden Fall in 0.2a beide Eingabekörper einzeln sowie die erwarteten dünnen Schichten prüfen. In 0.2b dieselben Geometrien und IDs erneut verwenden. Volumen allein trennt Spalt und Flächenkontakt nicht. Zusätzlich gehören Komponenten, geschlossene Fächer, Außenflächen, Selbstdurchdringungen, Orientierung und die tatsächliche Wandstärke zur Abnahme. Toleranzen an der jeweiligen Zielgröße ausrichten. Eine absolute Toleranz größer als das ganze Schnittvolumen würde einen leeren Schnitt fälschlich zulassen.

Die Kernfälle unter Achswechsel, Spiegelung und Zweierpotenz-Skalierung wiederholen. Die Ausgabe in einfacher Genauigkeit gesondert beurteilen. Bei einer 2 × 2 × δ m großen Platte um z = 1 m ist der Körper in f64 darstellbar. Die beiden z-Werte fallen in f32 zusammen. Schon 0.1 meldet hier beim GLB-Export `precision`. Eine Reparatur darf daraus weder eine dickere Platte noch einen stillen Erfolg machen.

**Abnahme von 0.2b.** Mengenidentitäten wie `V(A ∪ B) + V(A ∩ B) = V(A) + V(B)`, unabhängige Sollwerte, Kontaktart und Topologie gemeinsam prüfen. Die Fase an einer einzelnen geraden 90°-Kante der Länge L mit gleichen Rücksprüngen w entfernt bei freien Enden ein Volumen von `L · w² / 2`. Den Fall einer zu großen Fase und die Auswahl einer planaren Diagonale zusätzlich negativ testen. Ergebnisse mit neu angeordneten oder anders triangulierten Eingangsflächen vergleichen.
