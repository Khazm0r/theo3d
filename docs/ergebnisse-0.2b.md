# Theo 0.2b auf dem Ryzen 9 7950X

**19. Dezember 2026 · Windows 11 x64 · `theo 0.2.0-alpha.2`**

Theo vereint zwei geprüfte Körper, bildet ihre Schnittmenge oder zieht den zweiten vom ersten ab. Es unterscheidet getrennte Komponenten, Hohlräume und Durchbrüche. Eine einzelne konvexe 90°-Kante lässt sich anfasen. Die kurze Syntax und JSON v1 liefern dieselben Resultate. Das Werkzeug läuft lokal ohne Blender, Python, Netzwerk oder GPU. Für den Einbau in eine andere Anwendung sind außerdem die Rust-Bibliotheken `theo-geom` und `theo-io` verfügbar.

## Was aus der Übergabe erledigt ist

| Schritt der PC-Prüfung | Ergebnis |
|---|---|
| 1 · PC-Basislinie | Unveränderter Stand `0.2a`, zweimal 95 Tests, fünf [PC-Läufe](pc-0.2a.md), 14 Dreiecke nach der Teilung, vier Reparaturen und 7.524 Dreiecke beim Handwagen. Die Cloud-Daten blieben unverändert. |
| 2 · Ergebnistypen | Der [Vertrag](vertrag-0.2b.md) definiert acht Kontaktarten und fünf Ergebnistypen. `Solid` bleibt eine geprüfte geschlossene Hülle. |
| 3 · Randfälle und Schnittpunkte | Einfache Fälle bewahren Eingaben. Für Quader genügen exakte Zellen an den Eingabekoordinaten. Allgemeine Dreiecksnetze verwenden gemeinsame rationale Schnittpunkte, auch bei koplanaren Flächen. |
| 4 · Vereinigung, Schnitt, Differenz | Alle [zwölf unveränderten Paare](../tests/fixtures/v02.json) gegen die vorberechneten Volumina und eigene Flächenwerte geprüft. 864 Varianten mit Achswechsel, Spiegelung, drei Maßstäben und beiden Diagonalen je Eingabe. Zusätzlich dieselben zwölf Fälle mit Scherung für den allgemeinen Schnittpfad. |
| 5 · Fase | Echte Kanten beider Operanden mit verändertem Maßstab und veränderter Triangulierung. Prüfung von Materialabtrag, Fläche und Geschlecht. Planare Diagonalen und Überbreite an der tatsächlich ausgeschnittenen dünnen Wand werden abgewiesen. |
| 6 · Agentenzugriff | 72 Ausführungen über Kurzsprache und JSON für die drei Operationen auf allen Paaren. Tests für Sitzung, Fehlerkorrektur, Budget, Einheiten und Dateischutz. [Messwerte und Fehlermeldungen](../benchmarks/v02b-pc/context.json) sowie [Abhängigkeiten](abhaengigkeiten.md) dokumentiert. |

Die [Recherche zu Anthropics Rattle](rattle.md) ging der Implementierung voraus. Der wichtigste übernommene Ansatz ist die Trennung von Vertrag, Konstruktion und unabhängiger Kontrolle. Die Implementierung bleibt in Rust. Die Prüfungen sind empirisch. Ein formaler Beweis mit Rattle liegt nicht vor.

## Praktische Beispiele

```powershell
theo 'b2;b2@x1;+' -m v
theo 'b2;b2@x2;&' -m kind
theo 'b2;b1 1 4;-' -m g
theo 'b2;b;-' -m cavities
theo 'b2%0 1 .25' -m v
theo -f examples/bohrung.theo -o platte.glb
```

Die ersten fünf Antworten lauten `12.0`, `"empty"`, `1`, `1` und `7.9375`. Die letzte Zeile erzeugt eine 60 × 40 × 12 mm große Platte mit einem polygonalen Durchgangsloch von 18 mm Durchmesser über gegenüberliegende Eckpunkte. Den Durchmesser über gegenüberliegende Seiten eines Polygons bestimmt zusätzlich die Segmentzahl.

| Beispiel | Hüllen | Dreiecke | Geometrische Kontrolle |
|---|---:|---:|---|
| [Sockel](../examples/vereinigung.theo) | 1 | 68 | Kontaktfläche im Inneren entfernt |
| [Gedrehter Schnitt](../examples/schnittmenge.theo) | 1 | 28 | Volumen `16 · (√2 − 1)` m³ |
| [Kammer](../examples/kammer.json) | 2 | 24 | 8 m³ außen, 1 m³ innen, 7 m³ Material |
| [Bohrung](../examples/bohrung.theo) | 1 | 208 | 48 Segmente, Geschlecht 1 |
| [Fase](../examples/fase.theo) | 1 | 16 | 8 mm Rücksprung an einer 60 mm langen Kante, 1.920 mm³ Abtrag |
| [Durchbruch mit Fase](../examples/tunnel.theo) | 1 | 68 | Geschlecht 1, 5,984375 m³ Material |

## PC und Cloud

Für den gemeinsamen Stand 0.2a wurden 64 unabhängige Prüfungen derselben Ikosaederkugel pro Block ausgeführt. Bei einem Thread erreichte der PC **9.580 gegenüber 3.278 Prüfungen/s** in der Cloud, bei vier Threads **30.100 gegenüber 10.653**. Das entspricht 2,92× und 2,83×. Der lokale Spitzenwert lag bei 51.758 mit 16 Threads, gefolgt von 49.287 mit acht Threads und 42.135 mit 32 Threads. Für die größeren Threadzahlen und die neuen Modellierungsoperationen gibt es keine Cloud-Gegenmessung. Die [16 seriellen Phasen](pc-0.2a.md) lagen beim Faktor 1,01 bis 2,28.

## Messungen der neuen Operationen

Fünf Läufe unter Windows mit Rust 1.100.1, ohne zusätzliche Compilerflags. Der Kern misst eine Operation mit vorbereiteten Eingaben. Die separate CLI-Spalte enthält Prozessstart, Eingabeprüfung und Volumenabfrage. Beide Messungen schließen den Export aus. Der Speicherwert ist der Median der Spitzenbelegung des Arbeitsspeichers pro Prozess. Er enthält auch gemeinsam genutzte Seiten.

| Operation | Kern in µs | CLI in ms | Spitzenbelegung in MiB |
|---|---:|---:|---:|
| Vereinigung zweier Quader | 6,789 | 8,416 | 5,00 |
| Kammer aus zwei Quadern | 0,257 | 8,298 | 4,96 |
| Quadratischer Durchbruch | 59,675 | 8,495 | 5,01 |
| Schnitt mit 45° gedrehtem Quader | 2.968,600 | 10,972 | 5,23 |
| Bohrung mit 32 Segmenten | 7.483,100 | 15,848 | 5,30 |
| Eine Kante anfasen | 8,186 | 7,410 | 5,01 |

Für die Bohrung mit 128 Segmenten sank die CLI-Zeit von [218,198 ms vor der Optimierung](../benchmarks/v02b-pc/resources-before-filter.json) auf [49,601 ms](../benchmarks/v02b-pc/resources.json). Strikt getrennte Intervalle schließen unnötige exakte Tests aus. Bei gleichen gerundeten Koordinaten bleiben exakte Schlüssel getrennt. Der [Vergleich](../tools/measure/compare_v02b.py) zwischen den Ständen `0.2b-before-filter` und `0.2b-candidate` ergab bei 542 Aufträgen gleiche Rückgabecodes, gleiche Antworten und 527 bytegleiche Dateien. 15 Aufträge wurden von beiden Ständen abgelehnt. Die gesondert untersuchten extrem dünnen Kammern sind kein Teil dieses Gleichheitsvergleichs.

Die Messung verwendet jeweils drei Aufwärmblöcke und 31 Messblöcke je Kernphase. Angegeben ist der Median der fünf Laufmediane. Die Prozessergebnisse beruhen auf je elf Messungen nach drei Aufwärmstarts. [Methodik und Befehle](benchmarks.md) · [Umgebung und Prüfergebnisse](../benchmarks/v02b-pc/environment.json) · [Alle Rohdaten](../benchmarks/v02b-pc)

## Tokenkosten und Fehler

`o200k_base` zählt den Skripttext ohne Shell, Flags und Selektor. Die Antwort enthält das abschließende LF. Die acht Fälle liefern Einzelkosten. Das ist kein Vergleich mit vollständigen Blender- oder Agentenläufen.

| Skript | Abfrage | Antwort oder Diagnose | Tokens Eingabe / Antwort |
|---|---|---|---:|
| `b2;b2@x1;+` | `v` | `12.0` | 8 / 4 |
| `b2;b2@x2;&` | `kind` | `"empty"` | 8 / 3 |
| `b2;b1 1 4;-` | `g` | `1` | 9 / 2 |
| `b2;b;-` | `v` | `7.0` | 4 / 4 |
| `b2;c.5 4;-` | `t` | `144` | 8 / 2 |
| `b2%0 1 .25` | `v` | `7.9375` | 8 / 5 |
| `b2%0 2 .25` | `v` | `bevel_edge`, Grund `coplanar` | 8 / 23 |
| `b2%0 1 2` | `v` | `bevel_width`, Grenze strikt unter 2 | 8 / 29 |

`theo spec csg` kostet 51, `theo spec bevel` 34 und die gesamte Kurzreferenz 626 Tokens. Der [Skill](../skills/theo/SKILL.md) wächst von 313 auf 387 Tokens. Für die bisherigen 25 Aufgaben stimmen die Kosten des ersten Versuchs und der Korrektursequenz mit den archivierten Werten überein. Bei separaten Volumenabfragen ändern sich einzelne Dezimalstellen und damit die Tokenzahlen. Die vollständigen Berichte für diese Abfrage kosten jetzt 15.295 statt 15.282 Tokens, die gezielten Antworten 406 statt 407. Die frühere Einsparung von 75,56 % für den bisherigen Skriptkorpus liegt unter dem 90-%-Ziel. Für die neuen Operationen und vollständige Agentenläufe ist keine solche Einsparung nachgewiesen.

## Qualität und verbleibende Grenzen

- 127 von 127 Tests einschließlich der ausführbaren Rust-Dokumentation bestanden je Kombination aus Rust 1.85.0 und 1.100.1 sowie Debug und Release. Im Messwerkzeug bestanden 12 von 12 Tests je Profil mit Rust 1.100.1. Formatierung, Clippy mit Warnungen als Fehlern und Rustdoc waren erfolgreich.
- Ein [zusätzlicher Lasttest](../crates/geom/tests/sets.rs) mit 32 Threads prüfte 65.536 reproduzierbare Paare und 393.216 Operationen in beiden Richtungen. Der gesamte Testprozess meldete 144,36 s. Die Prüfer vergleichen Flächen, Mengenidentitäten und die erneut untersuchten Hüllen. Analytisch vorgegebene Sollwerte gelten für die getrennte Referenzsuite.
- Bei `thin_wall` bleibt die 2⁻³⁰ m starke Wand in f64 erhalten. Eine zu breite Fase liefert die exklusive Grenzbreite. Ein weiterer Test umfasst 18 Kombinationen für eine fast vollständig ausgehöhlte Box. Die Differenz zweier einzeln gerundeter Volumina konnte im Extremfall ein Sechstel des Materials verlieren. Bei starker Auslöschung werden die vorzeichenbehafteten Determinanten jetzt vor der Rundung exakt summiert.
- Der [Khronos-Validator](../benchmarks/v02b-pc/khronos.json) meldete bei 78 GLB- und glTF-Dateien sowie einem [Modell mit einer Million Dreiecken](../benchmarks/v02b-pc/million.json) jeweils null Fehler und Warnungen. Ein überschrittenes Limit ließ das vorherige Ziel intakt.
- Blender 5.3.0 bestand alle [16 Basisaufgaben](../benchmarks/v02b-pc/verify-base.json), [acht Varianten](../benchmarks/v02b-pc/verify-variants.json) und den [Handwagen](../benchmarks/v02b-pc/verify-wagon.json) mit insgesamt 188 Teilen. Bei den [sechs neuen GLB-Reimporten](../benchmarks/v02b-pc/roundtrip.json) waren alle sieben Hüllen mannigfaltig. Der größte relative Volumenfehler betrug 6,46 · 10⁻⁸ oder weniger. Die Innenhülle der Kammer hatte das erwartete negative Vorzeichen.
- Eine Mengenoperation je Auftrag, genau zwei Ausgangshüllen. Die Fase gilt für eine gerade konvexe 90°-Kante mit freien senkrechten Enden. `edges` nennt Kandidaten. Der allgemeine Schnittpfad hat eigene [Arbeitsgrenzen](../skills/theo/references/protokoll.md). Das Werkzeug verweigert nicht darstellbare, nicht mannigfaltige oder mehrdeutige Ergebnisse. Zum Beispiel scheitert der extrem dünne Schnitt `b2;b2@x1.9999999999999998;&` an der Dreiecksqualität. Er darf nicht als leere Menge gelten.
- Diese Abnahme ist nativ auf Windows erfolgt. Ein nativer macOS-Lauf, eine eigene Veröffentlichungslizenz, verkettete Mengenoperationen, Extrusion, Solidify, Subdivision, GPU-Rendering und MCP bleiben außerhalb dieser Übergabe. Die [Roadmap](roadmap.md) ordnet die nächsten Schritte ein.
