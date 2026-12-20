# Architektur und Entscheidungen

Die erste Schnittstelle von **Theo** ist ein endlicher, deklarativer Auftrag. Ein Agent kann ihn über stdin senden, Antworten prüfen, einzelne Parameter ändern und exakt denselben Auftrag auch als Datei ablegen. JSON v1 dient als ausdrückliche Langform. Für frühe Tokenmessungen enthält v0.1 bereits eine kompakte Befehlssprache. Typisierte Ausdrücke und eine vollständige DSL sind für v0.3 vorgesehen.

## Abhängigkeiten und Zuständigkeit

```text
Auftrag (Datei oder stdin)                       Rust-Aufrufer
          │                                           │
          ▼                                           │
  theo  — CLI, Kurzform und JSON v1 → Plan → Prüfung, Ausgabe
          │                         │                 │
          ▼                         ▼                 ▼
  theo-io  ─────────────────►  theo-geom ◄────────┘
  Szene, Formatregeln            Primitive, Mesh, Transformation
  Byteausgabe in Write           Topologie, Schnittprüfung, Metrik
```

| Pfad | Verantwortung | Darf nicht |
| --- | --- | --- |
| `crates/geom/src` | Reine Berechnung, rohe indizierte Dreiecke, per Prüfung erzeugte geschlossene Hülle | Pfade, CLI, JSON oder Grafik-API kennen |
| `crates/io/src` | Benannte validierte Teile, Formate und Genauigkeit der Ausgabekoordinaten | Dateien veröffentlichen, Fehler im Mesh still reparieren |
| `src` | Parameter, strikte Eingabe, Reihenfolge, Budgets, Ausgabevertrag, Fehlercodes, atomare Dateierstellung | Eigene geometrische Algorithmen implementieren |
| `tests`, `crates/*/tests` | Prozessvertrag, Referenzgeometrie, Dateiinhalte und Regressionen | Netz oder grafische Sitzung voraussetzen |
| `examples`, `benches`, `docs`, `skills/theo` | Aufträge, reproduzierbare Messungen, Entscheidungsprotokoll und Agentenanleitung | Eine weitere Implementierung der Modellierung enthalten |
| `tools/measure`, `tools/validate`, `benchmarks` | Vergleichskorpus, externes Lesen der Artefakte, Token- und Prozessmessungen, Rohwerte | Abhängigkeiten in den Modellierer einbringen |

Spätere Module entstehen erst bei Bedarf. Der Parser erzeugt typisierte Operationen mit Quellspannen. Eine Auswertungsschicht verwaltet Budgets und Namensbindung. CSG und aufwendige Oberflächenoperatoren arbeiten auf eigener Topologie und liefern wieder prüfbare Meshes. Attribute auf Ecken, separate Materialien und Kameras können eine Szenenschicht rechtfertigen, sobald ein zweiter Verbraucher neben dem Export existiert. Eine Render-API bekommt unveränderliche Szenendaten. Der CLI-Prozess bleibt auch ohne GPU und Grafiktreiber lauffähig.

## ADR 01 · Bibliotheken und Werkzeuge

Vor der Implementierung wurden per `cargo info` und anhand der Paketmanifeste Versionen, Lizenz, Mindestversion und Feature-Grenzen geprüft. Cargo-Workspace, Edition 2024, Resolver 3 und ein gemeinsames Lockfile. Eigene Crates verbieten `unsafe` und werden nicht automatisch veröffentlicht.

| Kandidat im geprüften Stand | Entscheidung und technischer Grund |
| --- | --- |
| [glam 0.34.3](https://docs.rs/glam/0.34.3/glam/) | `std` und `f64` ohne Standardfeature-Paket. `DVec3` und `DMat3` für Geometrie, keine Vektor-Bibliothek im Eingabeformat. Rust ab 1.85. |
| [libm 0.2.16](https://docs.rs/libm/0.2.16/libm/) | `sincos` aus Rust für wiederholbare Abtastung. Exakte Vierteldrehungen separat. Keine Bindung an OS-Trigonometrie. |
| [robust 1.2.0](https://docs.rs/robust/1.2.0/robust/) | Adaptive Orientierungsprädikate für Vorzeichen bei fast koplanaren Dreiecken. Keine regulären Dritt-Abhängigkeiten. Keine allgemeine exakte Konstruktion von Schnittpunkten. |
| [serde 1.0.230](https://docs.rs/serde/1.0.230/serde/) und [serde_json 1.0.157](https://docs.rs/serde_json/1.0.157/serde_json/) | Typisierte Grenzschicht, strikte Felder, `raw_value` für denselben Zahlenparser in beiden Eingabeformen, `float_roundtrip` beim Rücklesen. Auch glTF-Metadaten. Der Kern kennt die Datenformate nicht. |
| [serde_path_to_error 0.1.20](https://docs.rs/serde_path_to_error/0.1.20/serde_path_to_error/) | Fehlerpfad bis zum fehlerhaften Element für gezielte Korrekturen bei verschachtelten Aufträgen. |
| [clap 4.6.10](https://docs.rs/clap/4.6.10/clap/) | Ableitung von Unterbefehlen, Hilfe und Nutzungsfehlern. Ohne Farben und Vorschlagslogik. Nur in der CLI. |
| [base64 0.23.1](https://docs.rs/base64/0.23.1/base64/) | `std` ohne optionale SIMD-Pfade. Einbettung des Binärpuffers für eine eigenständige .gltf-Datei. GLB benötigt kein Base64. |
| [tempfile 3.27.0](https://docs.rs/tempfile/3.27.0/tempfile/) | Gleiches Verzeichnis, Aufräumen bei Fehlern und plattformübergreifendes Ersetzen per `persist`. Zusätzliche System-Crates bleiben auf die CLI beschränkt. |
| [rayon 1.12.0](https://docs.rs/rayon/1.12.0/rayon/) | Zurückgestellt. Thread-Pool und parallele Summen sind bei kleinen Aufträgen unnötig. Zunächst Arbeitsanteile messen. |
| [wgpu 26.0.1](https://docs.rs/wgpu/26.0.1/wgpu/) | Ab 1.2 optional für native Vulkan-Strahlen. Die Geometrie bleibt unabhängig vom Treiber. Siehe ADR 26. |

Die aufgeführten direkten Bibliotheken geben MIT oder Apache-2.0 zur Wahl an, `libm` MIT. Das Lockfile fixiert den aufgelösten Stand. Eine Veröffentlichung von Binärpaketen erfordert zusätzlich die Lizenztexte und Hinweise der tatsächlich eingebundenen Versionen. Diese Auswahl trifft keine Lizenzentscheidung für Theo.

## ADR 02 · Koordinaten und Rechenmodell

* Rechtshändig, +Z oben, Meter, Außenansicht gegen den Uhrzeigersinn. Primitive liegen mittig um den Ursprung. Drehkörper verwenden die Z-Achse. Positive Drehungen folgen der rechten Hand.
* Zusammenhängende Speicherbereiche für `f64`-Positionen und `[u32; 3]`-Indizes. Bei 1 Mio. Dreiecken und 0,5 Mio. Punkten etwa 24 MB Geometrie vor Hilfsdaten. Harte Normalen und UV-Nähte dürfen die geometrische Topologie später nicht auftrennen.
* Transformationen in Listenreihenfolge um den Weltursprung. Bei einer XYZ-Rotation wirkt X zuerst, dann Y, dann Z. Mit Spaltenvektoren ist die Matrix `Rz · Ry · Rx`. Bei ungerader Orientierungsspiegelung wird die Reihenfolge aller Dreiecke genau einmal umgekehrt. Nullskalierung und nicht endliche Werte sind Fehler.
* Zusammenhängende Operationen zuerst komponieren. Die Rohgeometrie wird vor der Freigabe auf entartete Dreiecke und Orientierung geprüft. Es gibt keine automatische Normalisierung der Szenengröße und kein Verschweißen mit einem globalen Abstand.
* Reproduzierbar sind Reihenfolge, Diagnose und Bytes eines festen Builds auf demselben Ziel. Tests vergleichen zusätzlich geometrische Größen über Toleranzen. Weder plattformübergreifende Bitgleichheit noch formal bewiesene Fehlerfreiheit werden zugesichert.

## ADR 03 · Vom Rohmesh zur Hülle

Ein `Mesh` darf unvollständig sein. Ein `Solid` ist nur nach erfolgreicher Prüfung konstruierbar und bietet schreibgeschützten Zugriff. Jede weitere Bearbeitung geht durch die Prüfung zurück. Pro Teil gilt eine geschlossene, zusammenhängende, orientierbare Hülle mit positiver Orientierung. Hohlräume mit separaten Innenhüllen benötigen später eine explizite Verschachtelungsregel.

1. Größen, Endlichkeit, Indizes, wiederholte Ecken, Flächenkondition und doppelte Dreiecke prüfen. Relative Schranke anhand der längsten Dreiecksseite. Dadurch bleibt die Prüfung unter einheitlicher Skalierung im unterstützten Bereich stabil.
2. Identische ungerichtete Kanten gruppieren. Randkanten, mehr als zwei Besitzer und gleichgerichtete Paare unterscheiden. Komponenten über **gemeinsame Kanten** ermitteln. Die Dreiecke um jeden Vertex müssen genau einen geschlossenen Fächer bilden.
3. Das Euler-Geschlecht `(2 − V + E − F) / 2` nur für eine tatsächlich geschlossene, orientierte Einzelhülle ausgeben. Flächen und signierte Tetraedervolumina mit lokalem Bezugspunkt und kompensierter Summe berechnen. Ein negativer Wert wird als Diagnose erhalten.
4. Eine räumliche Hierarchie über Dreiecksgrenzen verwirft disjunkte Paare. Für Kandidaten entscheiden Orientierungsprädikate über Schnitte und unerlaubte Kontakte. Gemeinsame Ecken und Kanten sind nur im topologisch vorgesehenen Umfang zulässig. Arbeitsgrenzen führen zu einem expliziten Fehler.
5. Die Szene ist eine geordnete Teileliste. Der Nachweis gilt je Teil. Teile dürfen einander schneiden. Mehrere Teile sind weder eine Boolesche Vereinigung noch ein Versprechen gemeinsamer Druckbarkeit. Deshalb kein Gesamtvolumen durch blindes Addieren.

## ADR 04 · Export und Fehlergrenzen

OBJ behält die f64-Koordinaten als Dezimalzahlen, STL ist binär und trägt keine Einheit. Für glTF 2.0 wird mit `(x, y, z) → (x, z, −y)` orientierungserhaltend nach Y-oben gedreht. .glb und .gltf teilen Geometrie und Metadaten. Das Textformat bettet seinen Puffer ein. v0.1 gibt geometrische Flächen ohne geglättete Eckattribute aus.

STL und glTF reduzieren Positionen auf f32. Ändert sich ein Wert, durchläuft die gerundete Geometrie erneut die gesamte Prüfung. Ein nicht positives Skalarprodukt von alter und neuer Flächennormale oder mehr als 0,1 % relative Änderung von Fläche oder Volumen führt zur Ablehnung. Das ist keine Garantie für eine anwendungsspezifische lokale Maßtoleranz. Die ursprüngliche Hülle kann trotz hoher f64-Qualität in f32 unbrauchbar werden, etwa bei kleinem Durchmesser in großer Weltentfernung. Die CLI schreibt in eine temporäre Datei beim Ziel, beendet den Puffer und ersetzt erst dann die Zieldatei. Das schützt vor Teilausgaben bei Anwendungsfehlern. Keine Zusage für Stromausfälle oder verteilte Dateisysteme.

## ADR 05 · Agentenvertrag und Sicherheit

Das Protokoll hat eine Versionsnummer, feste Einheiten, eindeutige Namen und explizite Operationen. Unbekannte Felder und doppelte IDs liefern Fehler. Die CLI hat einen maschinenlesbaren Modus mit genau einem Ergebnis für den Auftrag. Kein Timing oder Zufallswert in der regulären Ausgabe. Agenten können anhand von Code, Ort und Kennzahlen gezielt korrigieren. Keine Skriptausführung, Includes, Netzwerkzugriffe oder Dateipfade in der Szene. Eingabegröße, Teile, Operationen, Segmentzahlen, Dreiecke und Schnittarbeit sind begrenzt. Diese Schranken ersetzen keine Prozessisolation für feindliche Eingaben.

## ADR 06 · Tokenkosten als Entwurfsgröße

Eine vollständige Ausdruckssprache vor der Stabilisierung der Operatoren wäre verfrüht. Eine reine JSON-Schnittstelle hätte die Bewertung der Tokenziele bis v0.3 verschoben. Deshalb übersetzen `compact.rs` und `document.rs` beide in dieselbe endliche Liste von `Plan`. Es gibt keinen zweiten Geometriepfad. Nur die JSON-Form nimmt rohe Meshdaten an. Vorlagen, Muster und prozedurale Baugruppen sind Kurzform-Funktionen. Ihre Expansion ist als Liste von Primitiven mit Operationen darstellbar.

* **Nutzlast.** Implizite Standardmaße bleiben überschreibbar. Achsenkürzel, vorgefertigte Profile und Instanzen verringern Zahlenwiederholung. Lange Namen sind bei Generatorkommandos zulässig. Maßstab ist die tatsächliche Zählung mit einem versionierten Tokenizer. Die Auswertung kürzt keine Geometrie passend zum Budget.
* **Baugruppen.** `Assembly::expand` liefert dieselben `Instance`-Anweisungen wie von Hand platzierte Primitive. Höhe, Randabstand, Breite, Segmentierung und ähnliche Parameter bleiben zugänglich. `wheel` legt Speichen an die nominellen Radien. Polygonale Kontaktflächen können je Winkel Lücken oder Überschneidungen haben. Ein druckbarer Verbund braucht eigene Operationen.
* **Antwort.** Ein einzelner Auftrag meldet Erfolg als `{"ok":true}`. `-m` liefert genau eine ausgewählte Zahl oder Box, `-s` alle Werte. Die Sitzung antwortet standardmäßig mit der Dreieckszahl. Ihre letzte erfolgreiche Messung benötigt nur Namen und Kennzahlen. Ein explizites `?` erzeugt die vollständige Ausgabe erst bei Bedarf.
* **Korrektur.** Der aktuelle Entwurf bleibt auch nach einer abgelehnten Änderung erhalten. Eine eindeutige wörtliche Ersetzung vermeidet das erneute Senden des Programms. Ein mehrdeutiger Treffer, auch mit überlappenden Teilstrings, ändert nichts. Datei und Messwerte beziehen sich immer auf den letzten erfolgreichen Auftrag. Es gibt keine automatische Änderung der Entwurfsabsicht.
* **Eingabevertrag.** Eine numerische Unterläuferrundung auf null könnte etwa den oberen Radius eines Kegelstumpfs entfernen. Beide Parser prüfen deshalb den ursprünglichen Dezimaltext. Zähler bestehen aus Dezimalziffern. Benannte JSON-Objekte erzwingen wir explizit, da Serde Strukturen sonst auch als Positionslisten akzeptiert. Fehlerpfad und Text sind begrenzt.

Die Generatoren wurden mit Kenntnis des ersten Aufgabensatzes gewählt. Ein eigener zweiter Satz variiert Maße und Zusammensetzungen. Das [Messprotokoll](benchmarks.md) unterscheidet dieses Ergebnis, die Entwicklungsmessung, Einzelaufrufe und geteilte Werkzeuge. Für spätere Änderungen gehören Erfolgsquote, Geometrie und Kosten der Korrekturen zur Bewertung.

## ADR 07 · Zahlenbereich und Kosten der Validierung

Die Koordinaten einer geprüften Position sind null oder liegen betragsmäßig zwischen `1e-60` und `1e30` Metern. Das begrenzt die Exponenten für Kreuzprodukte, Normen und Determinanten. Das Doppelte der Dreiecksfläche muss größer als `64 · ε · L²` sein, wobei `L` die längste Kante ist und `ε` dem f64-Maschinenepsilon entspricht. Das sechsfache signierte Volumen muss eine relative Schranke aus der Summe der Beträge der sechs Produkte jeder Determinante überschreiten. Die Schranken sind konservative Qualitätsregeln. In Grenzfällen kann eine mathematisch gültige Fläche abgelehnt werden.

Die Topologieprüfung sortiert die drei Kanten je Dreieck mit der gegenüberliegenden Ecke als weiterem Schlüssel. Damit erkennt sie auch doppelte Flächen in nicht mannigfaltigen Kantengruppen. Union-Find gruppiert Dreiecke und Zyklen um jede Ecke zählen die lokalen Fächer. Die Schnittprüfung baut einen balancierten Baum aus achsenparallelen Boxen. Nach 32 Millionen überlappenden Boxpaaren je Hüllenprüfung folgt ein Fehler. Die Obergrenze für die ganze Szene liegt bei je einer Million Punkten und Dreiecken.

Bei dichten Fächern an Zylinderdeckeln trafen zahlreiche Kandidaten im gemeinsamen Mittelpunkt zusammen. Eine projizierte Gerade durch diesen Punkt und eine Kante trennt die beiden übrigen Punkte des zweiten Dreiecks gelegentlich strikt vom ersten. In diesem Fall folgt aus Konvexität, dass höchstens der gemeinsame Punkt übrig bleibt. Bei anderen Fällen entscheiden die ausführlichen Tests. Zusätzlich verwerfen streng gleichseitige Ebenenabstände ganze Paare. Ein Vergleich mit den vollständigen Kantentests über 12.000 reproduzierbare, nicht entartete Dreieckspaare und ein ganzzahliger Determinantentest sichern die Änderung ab. Messwerte vor und nach der Änderung bleiben separat erhalten.

## ADR 08 · Abgrenzung der Messwerkzeuge

Der eigene Cargo-Workspace unter `tools/measure` verhindert, dass Tokenizer, Tokenvokabular und Prozessmessung in den Laufzeitgraphen gelangen. `tiktoken-rs 0.12.1` liefert `o200k_base` in Rust. Die Prozessmessung über `wait4 0.2.0` läuft auf Linux in einem kleinen Hilfsprogramm. Der vorherige direkte Aufruf aus dem größeren Messprogramm lieferte für kleine Programme eine auffällig konstante RSS-Untergrenze. Ein separater Elternprozess senkt diesen Einfluss. Sein eigener Start liegt außerhalb des gemessenen Intervalls.

Blender-Python und der JavaScript-Adapter des Khronos-Validators sind optionale externe Testinstrumente. Sie werden vom Rust-Workspace weder gebaut noch geladen. Der hier verwendete Validator `2.0.0-dev.3.10` ist per npm-Lockfile einschließlich Integritätswert fixiert. Der unabhängige Formatprüfer ergänzt die eigenen Byte- und Geometrietests.

## ADR 09 · Symmetrie, Maßstab und wiederholte Platzierung

Ein Handwagen mit 106 Teilen ist geometrisch größer als die einfachen Vergleichsaufgaben. Ohne Kommentare und mit kurzen Bezeichnern benötigte die frühere Fassung noch 482 Skript-Tokens. Ein unabhängig formuliertes Blender-Skript mit lokalen Hilfsfunktionen kam auf 548. Besonders teuer waren wiederholte Positionen mit wechselnden Vorzeichen. Drei allgemeine Änderungen bewahren die Möglichkeit, später jede Abmessung separat zu ändern.

1. Verkettete Muster bilden ein begrenztes kartesisches Produkt. Die erste Schrittfolge läuft am schnellsten. Der Parser prüft das Produkt vor der Expansion. 256 ist die absolute Obergrenze noch vor Berücksichtigung weiterer Teile. Damit können auch lange Eingaben keine unbeschränkte rekursive Vervielfältigung auslösen.
2. `~x` behält das Original und erzeugt eine Kopie an der Ebene X=0. `~xy` wendet diese Regel nacheinander an. Der Geometriekern erhält ganz normale negative Skalierungen und korrigiert die Wicklung. Eine echte Spiegelkopie ändert die Händigkeit. Für gleich orientierte Kopien verwendet man stattdessen eine Reihe.
3. Ein führendes `mm` oder `cm` bestimmt die Einheit des gesamten Kurzprogramms. Eine einzige positive Skalierung am Ende der Transformationsliste bringt jedes Teil in Meter. Dadurch haben Maße, Platzierungen, Defaultlängen und generierte Formen dieselbe Einheit. Das JSON-Protokoll sowie alle Messwerte und Ausgaben behalten Meter. Die zusätzliche Skalierung zählt zum Operationslimit.

Die Kurzfassung des Handwagens benötigt 269 Tokens ohne abschließenden Zeilenumbruch. Den Anteil der einzelnen Entwurfsentscheidungen beurteilen wir über einen gemeinsamen Vergleich von Teilzahl, Dreieckszahl, Boxen, Fläche, Volumen, Geschlecht und beidseitigen Stichprobenabständen. Die Bauteilnamen der kompakten und der kommentierten Fassung unterscheiden sich. Wenn Folgeoperationen Namen voraussetzen, bleiben diese Teil der Nutzlast. Der Wagen war Entwicklungsfall dieser Erweiterung.

## ADR 10 · Optionale Halbkanten und eindeutige Herkunft

Für den [ersten Teil von 0.2](plan-0.2.md) bleibt `Solid` der einzige Typ, den der Export akzeptiert. `Solid::edit()` kopiert die geprüfte Eingabe als Entwurf, `into_edit()` übernimmt ihre Puffer. Der normale Modellierungsweg hält keine Nachbarschaftstabelle vor. Prüfung und Bearbeitung nutzen dieselbe Sortierung gerichteter Dreieckskanten. Der Editor benötigt keine neue Bibliothek.

Drei aufeinanderfolgende Eckplätze beschreiben die gerichteten Seiten eines Dreiecks. Nächste und vorige Seite werden aus dem Platz berechnet. Je Platz speichert `Link` nur die Gegenkante und eine Kanten-ID. Ein Eintrag je Punkt startet den Umlauf aus Gegenkante und Folgeplatz. Eine `HalfEdge` leiht den Editor aus. Rust verhindert, dass man sie über eine Änderung hinweg benutzt. Eine `EdgeId` gehört zu genau einem Entwurf. Die anfängliche Reihenfolge folgt den sortierten Endpunktpaaren. Nach dem Teilen ist die bisherige ID inaktiv. Eine frühere ID wird innerhalb dieses Entwurfs nie wiederverwendet.

Die lokale Teilung ergänzt einen Punkt und zwei Dreiecke. Jede der beiden alten Flächennummern bleibt bei einem Kind, das andere wird angehängt. `face_origin` nennt für beide das Dreieck beim Eintritt in den Editor. Zwei Segmente verweisen auf die bisherige Kante, zwei neue Kanten zum jeweils gegenüberliegenden Punkt auf die ursprüngliche Fläche. Das erlaubt wiederholte Teilungen. Für Flächen aus mehreren Operanden braucht 0.2b eine erweiterte Herkunft. Die IDs sind keine dauerhaften Namen über Export und erneutes Einlesen hinweg.

`EdgeKind` benutzt das Vorzeichen von `orient3d` für beide Seiten einer Kante. Exakte Koplanarität bezieht sich auf die gespeicherten Werte. Auch die Rundung einer Drehung kann ein von null verschiedenes Vorzeichen erzeugen. Eine spätere Auswahl nach Winkel ist eine eigene Entscheidung.

Die Halbierung prüft Grenzen, Koordinaten und beide entstehenden Dreiecke pro Seite vor jeder Änderung. Differenz der Halbvektoren relativ zur Kantenlänge und Abweichung der Flächennormalen mit Flächengewicht relativ zum halben Ursprungswert sind jeweils auf `1e-10` begrenzt. Das ist eine lokale Ablehnungsregel für Rundungsfehler. Sie verschiebt keine Punkte aufeinander. Die Neuzuordnung der Nachbarschaften benötigt nach dem Auffinden der Kante konstant viele Einträge, zuzüglich möglicher Puffervergrößerung. `commit()` prüft die Hülle aus den tatsächlichen Dreiecken vollständig und unabhängig vom Editor. Nur ein erfolgreicher Abschluss liefert einen neuen `Solid`.

## ADR 11 · Berechtigungen für Reparaturen an Rohdaten

Ein beschädigtes Netz kann keinen geschlossenen Umlauf garantieren. Deshalb arbeitet `Mesh::repair` auf dem rohen Netz vor dem Eintritt in den Editor. Die Vorgabe für alle vier Freigaben ist aus. Indizes, Positionen, Größen und Flächenkondition werden auch dann zuerst geprüft, wenn ein Element zur Entfernung vorgesehen sein könnte.

1. `weld` verbindet nur bereits referenzierte Punkte mit exakt gleichen Koordinaten. +0 und −0 zählen geometrisch gleich. Der kleinste referenzierte Eingabeindex bleibt erhalten. Nahe Punkte behalten ihren Abstand.
2. `dedup` behält beim selben ungeordneten Indextripel das erste Dreieck, auch bei entgegengesetzter Wicklung. Eine Änderung der verbleibenden Wicklung braucht zusätzlich `orient`.
3. `unused` entfernt unreferenzierte Punkte. Die Reihenfolge überlebender Punkte und Flächen bleibt bei der Verdichtung erhalten.
4. `orient` löst binäre Orientierungsbedingungen über den Flächennachbarschaftsgraphen. Gleich gerichtete Kanten verlangen unterschiedliche Umkehrungen der beiden Dreiecke. Ein Widerspruch beendet die Reparatur. Die globale Richtung wird nach der lokalen Ausrichtung aus dem signierten Volumen gewählt. Eine vollständige Prüfung einschließlich Fächern und Selbstkontakten bleibt erforderlich.

Der Bericht und Fehler innerhalb der Reparatur verwenden ursprüngliche Indizes. Bei Duplikaten und Verschweißungen ist die Reihenfolge `[entfernt, behalten]`. Kein verwendeter Punkt verschiebt sich. Das Delta des **Betrags** des eingeschlossenen Volumens wird nur für konsistente Ausgangswicklung ohne entfernte Elemente angegeben, sonst `null`. Eine beschädigte Eingabe bekommt damit kein erfundenes Ausgangsvolumen. Jede erfolgreiche Reparatur muss bei erneuter Anwendung unverändert bleiben.

## ADR 12 · Kurzer Zugriff ohne Kosten für Standardmodelle

Die optionale Angabe `shape.mesh.repair` in JSON v1 ist die Erlaubnisliste für genau ein Rohnetz. Ohne diese Angabe ändert sich die bisherige Validierung nicht. Auf eine erfolgreiche Reparatur folgt die Liste `split` des Teils in aktueller, gegebenenfalls verdichteter Indizierung. Dieselbe Auswertung erhält die Kurzform `b/0 1`. Die Teilungen passieren im lokalen Koordinatensystem vor allen affinen Transformationen. So kann eine große Weltverschiebung keine Reparatur von zuvor getrennten Punkten auslösen. Erst die geprüfte Ausgabe geht an die bestehende Formatschicht.

Die Obergrenzen gelten konservativ für die Eingabe zuzüglich aller Teilungen vor einer eventuellen Bereinigung. Je Teilung kommen ein Punkt und zwei Dreiecke hinzu. Teilungen und Transformationen teilen sich das Limit von 128 Operationen pro Teil. Das Protokoll speichert zwischen Sitzungsanfragen nur Kennzahlen und gegebenenfalls das Änderungsprotokoll. `?fix` liefert eine Zahl. Die detaillierte Liste wird lediglich für die vollständige Ausgabe serialisiert. Bisherige Aufträge ohne die neuen Felder behalten ihr Ausgabeformat.

## ADR 13 · Eine Materialgrenze aus geprüften Hüllen

Die neue Rust-Methode `Solid::boolean(op, &b)` liefert einen `BooleanResult`. Der [Vertrag](vertrag-0.2b.md) trennt die Lage der Operanden von der Art des Ergebnisses. Eine `Component` hat genau eine Außenhülle und beliebig viele Innenhüllen innerhalb der Ressourcenlimits. Das innere Netz bleibt ein gewöhnlicher, nach außen gewickelter `Solid`. `Scene::from_boolean` erhält die Rolle, und erst die Ausgabe kehrt für Hohlräume die Wicklung um. Alle vier Formate verwenden dieselbe Zuordnung. Gewöhnliche Baugruppen behalten die bisherige unabhängige Prüfung ihrer Teile.

Ein regulärer Schnitt hat nur dann Volumen, wenn sich die Innenräume treffen. Bei reiner Kanten- oder Punktberührung ist die Vereinigung messbar, aber als eine exportierbare Materialgrenze unzulässig. Vor der Ausgabe in f32 werden Hüllen, gegenseitige Kontakte und das verbleibende Materialvolumen geprüft. Die Richtung der Flächen sowie die Zahl und Zuordnung der Komponenten sind Teil des Ergebnisses.

Jede neue Fläche besitzt eine `FaceSource`. `Triangle` referenziert das Ursprungsdreieck eines Fragments. `Plane` bezeichnet die Stützebene eines Dreiecks, wenn eine neue Triangulierung mehrere ursprüngliche Dreiecke überspannt. Diese schwächere Aussage ist beispielsweise bei zwei Quadern mit gemeinsamer oberer Ebene erforderlich. Die Daten sind über die Rust-API lesbar.

## ADR 14 · Gemeinsame Schnittpunkte und Rechenaufwand

Die Idee der Flächenzerlegung und anschließenden Auswahl ist in [Mesh Arrangements for Solid Geometry](https://www.cs.columbia.edu/cg/mesh-arrangements/index.html) beschrieben. Die [Manifold-Dokumentation](https://github.com/elalish/manifold/wiki/Manifold-Library) zeigt, warum geometrische und topologische Kriterien getrennt betrachtet werden müssen. Die Theo-Implementierung verwendet eigene Datenstrukturen und eigene Regeln für Kontakt und leere Mengen. Sie geht von den gespeicherten f64-Positionen aus. Ein Längen-Epsilon beim Verschweißen würde die Fälle `gap` und `thin_wall` verfälschen.

1. Getrennte Hüllboxen, identische Netze und Quader haben schnelle Pfade. Für einen Quader muss jedes Dreieck vollständig auf einer seiner sechs Grenzebenen liegen. Der Quaderpfad zerlegt den Raum an den gegebenen Koordinaten und wählt nur Übergänge von Material nach außen. Eine Trennebene entfällt nur, wenn sich beim Überschreiten in keiner Zelle die Materialbelegung ändert. Eine echte dünne Wand bleibt erhalten.
2. Für allgemeine Hüllen ermittelt der bestehende räumliche Index Paare überlappender Dreiecksboxen. Rationale homogene Koordinaten mit positivem Nenner und ohne gemeinsamen Teiler geben unabhängig konstruierten Schnittpunkten denselben Schlüssel. Eine gemeinsame Tabelle versorgt beide Operanden. Bei Koplanarität wird das überlappende Polygon beschnitten. Die Einschnitte beider Seiten müssen in der jeweiligen Triangulierung enthalten sein.
3. Für Punktlagen dienen exakte Orientierungen in einer geeigneten Projektion. Ein halboffener Strahltest in Richtung +X zählt die Schnittpunkte an einer gemeinsamen Kante konsistent. Die Auswahl der Fragmente folgt der [Wahrheitstabelle](vertrag-0.2b.md). Innenflächen der Differenz werden während der Auswahl umgekehrt. Auf exakt ebenen Flächen sind Diagonalwechsel möglich. Auch überflüssige Zwischenpunkte auf einer nachgewiesenen Geraden können entfallen.
4. Eine getrennte Intervallprüfung nutzt die Monotonie der Rundung. Strikt getrennte gerundete Intervalle schließen einen Schnitt aus. Gleiche gerundete Endpunkte bleiben Kandidaten. Erst die Rechnung mit ganzen Zahlen entscheidet über Berührung, Deckung und Einschnitte. Der Cache für die Ausgabe speichert einen f64-Wert je exaktem Punkt. Zwei exakte Punkte mit gleichem Rundungswert behalten unterschiedliche IDs.
5. Die Ausgabe trennt kantenverbundene Stücke, bestimmt ihre Rollen und validiert jede fertige Hülle samt Fächern und Selbstkontakten. Sie prüft zudem die Trennung verschiedener Hüllen und ordnet innere Grenzen zu. Wenn nach Abzug der Hohlräume höchstens 1/64 des Außenvolumens übrig bleibt, werden die Determinanten der gespeicherten Punkte mit gemeinsamen Zweierpotenz-Nennern summiert. Erst das Nettoergebnis wird in f64 umgewandelt. Diese Regel verändert keine Geometrie.

`num-bigint`, `num-integer`, `num-rational` und `num-traits` übernehmen die Ganzzahl- und Bruchrechnung. Lizenzen und deklarierte Mindestversionen stehen in der [Paketliste](abhaengigkeiten.md). Die [Budgets](../skills/theo/references/protokoll.md) begrenzen insbesondere die Zahl der Schnittpunkte und den Aufwand für die erzwungenen Kanten. Bei Mehrdeutigkeit, Überschreitung oder nicht darstellbaren Dreiecken endet die Konstruktion mit einem Fehler. Die Ausführung beweist keine Vollständigkeit des Algorithmus für alle denkbaren Netze.

## ADR 15 · Lokale Fase

`Solid::bevel` verwendet die Fächer an beiden Endpunkten einer geraden, konvexen 90°-Kante. `bevel_edges` schließt konkave Kanten und ebene Hilfsdiagonalen aus. Die Endflächen müssen senkrecht zur Kante sein. Aus den benachbarten Strecken ergibt sich eine strikte obere Grenze für den gleichen Rücksprung w auf beiden Seiten. Die übrige Geometrie bleibt lokal unberührt. Ein globaler Schnitt mit einer Ebene könnte an einem konkaven Körper weit entfernte Teile abschneiden.

Zwei zusätzliche Punkte und vier zusätzliche Dreiecke ersetzen die Ecke. Für die Kantenlänge L betragen der Volumenverlust `L · w² / 2` und der Flächenverlust `(2 − √2) · L · w + w²`. Die vollständige Netzprüfung sowie die Kontrollen von Volumen, Fläche und Geschlecht laufen nach dem Eingriff. Das Ergebnis muss in der Zielpräzision gültig bleiben. Ein erfolgreicher Schnitt kann im selben Auftrag eine solche Fase erhalten, sofern er genau eine Hülle ergibt.

## ADR 16 · Material in mehreren Schnitten

Ein `Solid` ist weiterhin eine einzelne, nach außen orientierte Hülle. `BooleanResult` beschreibt Material. Eine Komponente besteht aus einer Außenhülle und ihren direkten Hohlräumen. Weitere Komponenten können sich innerhalb dieser Hohlräume befinden. Die Orientierung einer Innenhülle wird beim Einsetzen in die gemeinsame Grenzfläche umgekehrt. Auf diese Weise verschließt ein späterer Schnitt keine vorher erzeugten Löcher. Die Herkunft verweist auf die unmittelbar beteiligten Eingaben. Die Reihenfolge ist Außenhülle, zugehörige Hohlräume, nächste Komponente.

Die [Verkettung](../crates/geom/src/boolean/chain.rs) behandelt die leere Menge nach den Mengenregeln. Eine Vereinigung mit reinem Kanten- oder Punktkontakt bleibt nur abfragbar. Für getrennte geschlossene Hüllen kann die jeweils direkt umschließende Hülle durch strikte Einschachtelung der Begrenzungsboxen und anschließende Punktklassifikation ermittelt werden. Die Box allein reicht bei einem Rohr nicht aus. In der resultierenden Hierarchie müssen sich Material und Hohlraum auf jeder Stufe abwechseln. Beim Export nach f32 wird auch die Elternzuordnung verglichen. Damit fällt etwa eine Insel auf, die nach der Rundung in einem anderen Hohlraum läge.

## ADR 17 · Unterschiedliche Rücksprünge

Die erweiterte [Fase](../crates/geom/src/bevel.rs) ordnet die erste Breite der Fläche zu, auf der die Kante vom kleineren zum größeren Index läuft. Die zweite Breite gehört zur Gegenfläche. Das Vertauschen der Endpunkte ändert diese Zuordnung nicht. `-m chamfers` gibt für beide Richtungen die offenen lokalen Grenzen aus. Die allgemeine Geometrieprüfung kann innerhalb dieser Grenzen weitere Fälle verwerfen, etwa einen Kontakt mit einer entfernten Fläche.

Für eine gerade konvexe Kante der Länge L mit Innenwinkel α und Rücksprüngen a und b ist `c = √(a² + b² − 2ab cos α)` die Breite der neuen Fläche. Vom Volumen verschwinden `L ab sin α / 2` und von der Oberfläche `L(a + b − c) + ab sin α`. Der letzte Term zählt die beiden entfernten Dreiecke an den senkrechten Enden. Bei 90° und a = b ergeben sich die Formeln aus ADR 15. Die bisherige Syntax bleibt auf diesen Spezialfall beschränkt.

## ADR 18 · Versionierte Sprache und gemeinsamer Plan

Der Vorspann `v3;` trennt die [Ausdruckssprache](../skills/theo/references/v3.md) von der bisherigen Kurzform. Lexer und Parser halten die ursprünglichen UTF-8-Bereiche fest. Die Namensauflösung und Typprüfung behandeln Größen und Vektoren vor der Netzberechnung. Die Signaturen für Grundformen verweisen auf dieselbe [Tabelle](../src/language/functions.txt) wie `theo spec fn`. Schleifen werden unter einem festen Budget in geordnete Operationen aufgelöst. Die JSON-Variante lässt nur Rückverweise auf frühere Knoten zu. Beide Wege führen durch die [statische Prüfung und Ausführung](../src/language/graph.rs). Der Migrationspfad erhält die gemeinsame Anwendung alter Transformationsfolgen, damit die Reihenfolge der Rundungen gleich bleibt.

`--plan` erzeugt keine Dreiecke. Die Prüfung umfasst die expandierten Eingaben, bekannte Indizes, Referenzen und statisch bestimmbare Kosten. Das tatsächliche Ergebnis eines Schnitts lässt sich daraus noch nicht ablesen. Die Ausführung überprüft deshalb zusätzlich jede Zwischengröße und die fertige Ausgabe. Sie markiert die vom Ergebnis aus erreichbaren Knoten, wertet sie einmal in Reihenfolge aus und gibt einen Körper nach dem letzten Zugriff frei. Die Obergrenzen für lebende und verarbeitete Dreiecke sind logische Kosten. Sie stellen keine Grenze für den gesamten Arbeitsspeicher in Bytes dar.

## ADR 19 · Letzter gültiger Sitzungsstand

`-i --cache-tris N` aktiviert einen [Sitzungsspeicher](../src/language/cache.rs). Er gehört genau einem Prozess. An derselben Knotenposition müssen die vollständige codierte Operation und rekursiv alle Eingaben übereinstimmen. Änderungen der Geometrie werden so auch bei unverändertem Text eines Folgeknotens erkannt. Ein eingefügter Knoten kann weitere Treffer verhindern. Die strikte Zuordnung erlaubt einen linearen Durchlauf ohne unscharfen geometrischen Vergleich.

Treffer kosten im logischen Arbeitsbudget genauso viel wie eine Neuberechnung. Der neue Speicher wird neben dem vorherigen aufgebaut. Ein gültiger Treffer kann seine Daten mit dem vorherigen Stand teilen. Die beiden Speicher haben jeweils eine eigene Obergrenze von N Dreiecken. Erst mit dem erfolgreichen Abschluss einschließlich der verlangten Dateiausgabe übernimmt die Sitzung Messwerte und Speicher. Fehler lassen diese Daten unangetastet. Der fehlerhafte Quelltext bleibt zur Korrektur mit `^alt=>neu` verfügbar.


## ADR 20 · Bild und Modell teilen eine geprüfte Szene

`theo-render` hängt von `theo-io` und `theo-geom` ab. Der Modellierer übergibt eine fertige Szene und ein [eigenes Gestaltungsobjekt](../skills/theo/references/bilder.md). Damit behalten Kurzform, JSON, der parametrisierte Plan und die Sitzungswerte ihre geometrische Bedeutung. Die Eingabedatei für Materialien enthält weder ausführbaren Code noch Pfade zu externen Texturbildern. Die einzige neue direkte externe Bibliothek ist `png`. Sie schreibt sowohl die Bildausgabe als auch eingebettete Texturen.

Geometrische Eckpunkte bleiben gemeinsam indiziert. Glättung und Projektion liefern Attribute je Flächenecke. Der gestaltete Export bildet daraus pro Teil die tatsächlich benötigten Kombinationen aus Punkt, Normale und UV. Ein flach schattierter Würfel hat acht Positionen und 24 Attributkombinationen. Die ursprüngliche Orientierung, einschließlich nach innen weisender Materialgrenzen von Hohlräumen, kommt zentral aus der Szene. Der Export ohne Gestaltung behält seine bisherige Struktur.

## ADR 21 · Erst die direkte Suche, dann die räumliche Beschleunigung

Die kleine direkte Strahlsuche bleibt als Referenz für Tests erhalten. Zur Laufzeit verwendet der [Bildpfad](render.md) einen auf CPU aufgebauten Baum aus Hüllboxen. Die Teilung am Median beschränkt die Tiefe bei dünnen und überlappenden Teilen. Beim Aufbau gilt dieselbe Flächennummer wie in der direkten Suche. Treffen zwei Dreiecke exakt gleichzeitig, gewinnt die kleinere Nummer. Das verhindert einen Einfluss der Baumreihenfolge auf die Teilkennung.

Bildzeilen sind unabhängig. Der Seed bestimmt Textur und Lichtwege, die Abtastung der Silhouette bleibt fest. Ein Rauschfilter verarbeitet getrennte Puffer, damit kein Nachbar von der Reihenfolge der Threads abhängt. Automatisch kommen höchstens 32 Threads zum Einsatz. Die CLI kann weniger oder bis zu 64 anfordern. Start, Aufbau, Beleuchtung und Speicherung gehen gemeinsam in die [Messung](../benchmarks/v04-pc/speed.json) ein. Es gibt bisher keinen Leistungsvergleich mit einem GPU-Backend.

## ADR 22 · Sechs Ausgaben, ein verlässlicher Dateistand

Die Geometriekanäle kennen weder Studioboden noch Hintergrund. Die Kennung bezieht sich auf ein Teil im Zentrum des Pixels. Nur dafür gibt es stets genau einen Strahl. Für die Tiefe sind Kamera und Nah- und Fernebene Bestandteil der abfragbaren Bilddaten. Ein vorübergehender Fehler beim Einlesen der Gestaltung, Berechnen, Kodieren oder Schreiben darf kein früheres Ergebnis veröffentlichen oder zerstören.

Die [CLI](../src/output.rs) schreibt zunächst eine temporäre Datei im Zielverzeichnis und schließt die Ausgabe einschließlich des Schreibpuffers ab. Erst dann ersetzt sie die Zieldatei. Die Sitzung veröffentlicht die neuen Messwerte nach diesem Schritt. Eine Umbenennung im selben Verzeichnis schützt vor einem halb geschriebenen Ziel. Eine Garantie gegen Stromausfall oder konkurrierende Autoren folgt daraus nicht.

## ADR 23 · Eine Korrektur ist auf Zahlen im Ausgangstext begrenzt

Die [Agentenschnittstelle](../skills/theo/references/agent.md) erhält einen versionierten Auftrag. Parser und Typprüfung liefern für die erlaubten Bindungen Zahlenbereich, Einheit, Position im Original und Abhängigkeiten. Das Dezimalraster vermeidet ein Aufsummieren binärer Rundungsfehler. Ein Vorschlag ersetzt exakt die erlaubten Literale im Original. Alle übrigen Zeichen bleiben erhalten. Bei einem Fehler in der Form geben die Fundstelle und die erreichbaren Stellgrößen eine lokale Reihenfolge für die ersten Versuche vor.

Die Ziele sind Intervalle in SI-Einheiten oder feste Bildmessungen. Für jedes Ziel ermittelt Theo die Entfernung zum zulässigen Intervall. Bei einem gültigen bisherigen Modell muss mindestens eine dieser Abweichungen sinken und keine darf steigen. Kompensierende Änderungen an mehreren Bindungen können als ein gemeinsamer Versuch die Mitte einer Anordnung erhalten. Die Suche kombiniert affine Beziehungen, Beobachtungen aus früheren Schritten und lokale Versuche auf dem Raster. Keine dieser Schätzungen umgeht eine vollständige Prüfung des Vorschlags. Wiederverwendet werden nur geprüfte Teilergebnisse. Die Suche kann an einer schlechten lokalen Lösung stehen bleiben. Ein Ergebnis mit offenen Zielen liefert Status 4.

Bei Ansichten erhalten Start und Versuch dieselbe orthografische Kamera und Auflösung, ebenso dieselbe Zuordnung von Objekt-IDs nach den Namen im jeweiligen Ergebnis. Die Sichtbarkeit folgt der vordersten Fläche im ID-Bild. Ein verdeckter Körper hat andere sichtbare Maße als sein räumlicher Begrenzungsrahmen. Eine bessere Pixelzahl allein beweist weder Formtreue noch physikalische Funktion.

## ADR 24 · Kosten und wiederholbare Entscheidungen

Ein Journal enthält den Ausgangsauftrag und die Entscheidungen. Beim Fortsetzen berechnet Theo jede Beobachtung neu und weist abweichende Entscheidungen oder unpassende Aufträge zurück. Eine Zeitschranke gilt pro Aufruf und wird zwischen Schritten geprüft. Die schon getroffenen Änderungen und ihre Textkosten werden im Gesamtbudget nur einmal gezählt. Der Ablauf ohne Zeitdaten bleibt vergleichbar. Die CLI schreibt ein gültiges Zwischenergebnis nur auf ausdrücklichen Wunsch. Das Belegverzeichnis enthält auch die ursprüngliche Eingabe und Messbilder.

Jeder Versuch belastet das Budget, auch ein verworfener. Für das kompakte Änderungsprotokoll reserviert Theo vor dem Versuch eine konservative Obergrenze und rechnet anschließend seine wirkliche UTF-8-Länge ab. Diese Bytezahl ist eine Obergrenze für den Byte-Tokenizer. Das getrennte Messwerkzeug zählt die tatsächlichen Tokens von Auftrag, Antworten und optionalem MCP-Dialog. Für die Schlussmeldung und Referenzen wird kein Sprachmodell aufgerufen. Der Adapter startet den lokalen CLI-Prozess für Inline-Aufträge. Pfade für Ausgaben und die Wahl eines Fremdprogramms sind keine Felder des Werkzeugs.

## ADR 25 · Parallele Teile mit stabilen Ergebnissen

Unabhängige Bauteile können mit `try_parts` in der Geometriebibliothek, im Aufbau der Kurzsprache, bei benachbarten v3-Platzierungen desselben Ausgangskörpers und bei der Prüfung der Exportpräzision parallel bearbeitet werden. Die Vorprüfung der Arbeitsmenge geschieht vor dem Start der Gruppe. Die Reihenfolge der Rückgaben, der Reparaturmeldungen und des maßgeblichen Fehlers folgt dem Auftrag. Schwere Aufgaben werden zuerst verteilt. Bei einem Fehler bleiben früher nummerierte Aufgaben maßgeblich. Globale Prüfungen bleiben erhalten.

Die nach Dreiecken begrenzte Gruppe verwendet standardmäßig bis zu 16 Threads, einstellbar über `THEO_JOBS` bis maximal 32. Kleine Aufträge bleiben seriell. Mehr Threads bringen bei kleinen Gruppen keinen verlässlichen Vorteil. Die Renderer-Einstellung bleibt davon unabhängig. Die [Messreihen](../benchmarks/v05-pc/workers.json) enthalten Einzelwerte für 1, 2, 4, 8, 12, 16, 24 und 32 als Obergrenze.

## ADR 26 · Rechenpfad für Bilder

Die CPU bleibt die Referenz. Die neue Gerätewahl betrifft die Bildberechnung. Modellbau, Topologie, Export und die Messungen der lokalen Korrektursuche bleiben davon getrennt. Das vermeidet einen Treiberzugriff beim Modellieren. Ein Auftrag ohne Geräteoption behält seinen bisherigen CPU-Bericht. `auto` dokumentiert einen Rückfall. `gpu` liefert in diesem Fall einen Fehler, bevor die Zieldatei veröffentlicht wird.

Der optionale [GPU-Pfad](../crates/render/src/gpu/mod.rs) verwendet ein gemeinsames Koordinatensystem für die vorbereiteten Netze. Für jeden Prototyp entsteht eine Beschleunigungsstruktur. Eine zweite Ebene trägt die Instanzen mit Transformation und Objektkennung. Vulkan bearbeitet die Schnittabfragen. Die eigenen Shader berechnen Oberflächen, Sichtbarkeit durch Glas, indirekte Beleuchtung und Lufteffekte. Pro Auftrag wird ein begrenzter Bildstreifen in festen Probenschritten bearbeitet. Der Prozess hält das Gerät und die Pipeline für weitere Aufträge bereit. Bei einem Fehler verwirft er sie.

Die Ausgabepfade teilen sich Rekonstruktion und Tonkurve auf der CPU. Einzelpräzision und die Schnittregeln des Treibers können insbesondere bei überlappenden Flächen andere Ergebnisse liefern. Der Test der Shader ohne Grafikkarte, die CPU-Tests und die mit `--ignored` gestarteten [Gerätevergleiche](../crates/render/src/tests/studio12.rs) haben daher unterschiedliche Aufgaben. Der [Leitfaden](gpu.md) dokumentiert Grenzen und Messmethoden.
