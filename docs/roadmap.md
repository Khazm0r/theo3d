# Entwicklungsplan

Die Reihenfolge folgt den Abhängigkeiten im Kernel. Ein Meilenstein ist erst abgeschlossen, wenn seine Messungen und Fehlerfälle wiederholbar sind. Die ursprünglichen Ziele und Messungen bleiben zur Einordnung der Versionen erhalten. Den geprüften Stand der ersten Fassung hält der [Bericht](../Abschlussbericht.md) fest.

| Stand | Nutzbares Ergebnis | Wichtigste Abhängigkeit |
| --- | --- | --- |
| 0.1 | Validierte Primitive, Transformationen, Agenten-CLI und vier Dateiformate | Mathematische und numerische Konventionen |
| 0.2a | Editierbare Dreieckstopologie und ausdrückliche Reparatur | Geprüfte Hüllen, Herkunft und gemeinsame Grenzfälle |
| 0.2b | Boolesche Operationen und Bevel | Geprüfte Topologie, Schnittkonstruktionen und dieselben Grenzfälle |
| 0.3 | Erweiterung der Kurzform zur typisierten DSL mit Quellbezug | Stabile Operationen und Budgets |
| 0.4 | Materialien und reproduzierbare Vorschauen | Attribute, Szene und unabhängige Bildtests |
| 0.5 | Agentenkreislauf mit gezielter Korrektur | Diagnosen, Ansichten und Benchmark-Aufträge |
| 0.6 | [Detailstufen und Kollision](ergebnisse-0.6.md) | Volumen, Silhouette und Topologie |
| 0.7 | [UV-Inseln und Texturen](ergebnisse-0.7.md) | Geprüfte Attribute und Materialgrenzen |
| 0.8 | [Pflanzen, Gelände, Bauteile](ergebnisse-0.8.md) | Wiederholbare Seeds und Anschlüsse |
| 0.9 | [Instanzen und Szenen](ergebnisse-0.9.md) | Wiederverwendbare Geometrie und Laufzeitmessungen |
| 1.0 | [Stabile CLI und Quellstand](ergebnisse-1.0.md) | Kompatibilität, Tests und Dokumentation |
| 1.1 | [Profilkörper, Materialien und Licht](ergebnisse-1.1.md) | Kurven, Glas, Volumenlicht und paralleler Aufbau |
| 1.2 | [Nativer GPU-Renderer](ergebnisse-1.2.md) | Vulkan Ray Queries, Instanzen, Flächenlicht, Kamerablende und Schichtmaterialien |
| 1.3 | [Wasser, Wald und Licht](ergebnisse-1.3.md) | Bewegte Strömung, indirektes Licht, Höhennebel und organische Oberflächen |

## Durchgängige Zielgrößen

Für jeden Versionsschritt werden die Skript-Tokens und die Kosten des gesamten Austauschs mit denselben Aufgaben, Einheiten, Ausgabequalitäten und demselben Tokenizer nachgemessen. Ziel sind mindestens 90 % weniger Skript-Tokens gegenüber Blender-Python und 70–90 % weniger Gesamt-Tokens einschließlich Werkzeugen, Fehlern und Korrekturen. Eine Verbesserung durch geringere Segmentierung, ausgelassene Arbeit, versteckte gemeinsame Hilfsskripte oder schlechtere Erfolgsquote gilt nicht als Fortschritt. Der bisherige Stand erreicht die Ziele nur unter bestimmten Vergleichsbedingungen.

Für neue Operatoren zuerst typische Parameterverteilungen und Fehler erheben. Kurze Befehle und wiederverwendbare Generatoren anschließend an getrennten Beispielen prüfen. Pro Version Entwicklungsfälle, unveränderte Kontrollfälle und vorab festgelegte neue Aufgaben getrennt berichten. Ein vollständiger Agententest erfasst auch Skill, Referenz, Werkzeugbeschreibungen, Bildkosten und alle gescheiterten Versuche.

## v0.1 · Geometrie und Austausch

1. **Kern**. Geordnete, geteilte Positions- und Indexlisten, Einheiten, Achsen, Konvention zur Wicklung und Affintransformationen. Quader, Kugeln, Kegel und Stümpfe, Zylinder, Torus und Rohr. Abnahme über exakte Polyederwerte und Konvergenz zu gekrümmten Idealflächen.
2. **Prüfung**. Rohmesh und validierte Einzelhülle trennen. Defekte Eingaben liefern reproduzierbare Fehler einschließlich lokalisierbarer Indizes. Randkanten, Winding, Vertex-Fächer, Mehrfachflächen, Selbstkontakte, zusammenhängende Komponenten, Geschlecht, Fläche, Volumen und Hüllbox abdecken.
3. **Austausch**. OBJ, binäres STL, GLB 2.0 und eigenständiges glTF 2.0. Abnahme durch unabhängiges Lesen der Bytes, korrekte Orientierung und Grenzen, Einhaltung von Alignment und Längen, Y-oben für glTF sowie einen externen Validator.
4. **CLI**. JSON-Aufträge, Ein- und Ausgabe per Terminal oder Prozess, kompakte Referenz, eigene Agentenanleitung und strikte Limits. Tests für Fehlerebene, reproduzierbare Artefakte und unbeschädigte Zieldateien nach abgelehnten Aufträgen.
5. **Basislinie**. Fixierte Szenen, Messung pro Verarbeitungsschritt und separat über den CLI-Prozess, reale Fehlerquote und dokumentierte Hardware. Plattformmatrix und Wiederholung mit optimiertem Build. Keine pauschale Rangliste aus Fremdwerten.

**Umgesetzt** sind die Kernfunktionen einschließlich zweier Kugeltypen und Kapseln, vier prozeduraler Baugruppen, Budgetprüfung, kompakter Befehle, Vorlagen, Transformationen mit Spiegelung, Spiegelkopien, verketteter Reihen, radialer Wiederholung und der Sitzung mit gezielten Korrekturen. Die kurze Syntax und die Sitzung wurden für frühe Tokenmessungen vorgezogen. Die eigene Bibliothek benötigt keine externe Modellierungssoftware.

**Quellstand 0.5** mit [MIT-Lizenz](../LICENSE). Windows x64 ist seit der [PC-Messung](pc-0.2a.md) nativ geprüft. Eine native Prüfung auf macOS und die Prüfung der jeweiligen Lizenzhinweise für spätere Binärpakete bleiben offen.

## v0.2 · Bearbeitung und CSG

Der [PC-Bericht zu 0.2b](ergebnisse-0.2b.md) dokumentiert die Umsetzung für zwei Eingabekörper und die erste lokale Fase. Mehrere aufeinanderfolgende Mengenoperationen, beliebige Fasenwinkel und gerundete Kanten gehören zu möglichen Erweiterungen.

Der [Zweistufenplan](plan-0.2.md) legt gemeinsame Eingaben und Sollwerte fest. Reparaturen wandern an den Anfang. Die Abnahme für den zweiten Schritt bleibt eigenständig.

* **0.2a**. Die Nachbarschaft nur beim Bearbeiten speichern. Flächen- und Kantenidentitäten mit Herkunft, lokale Kantenteilung auf beiden Seiten, explizite Reparatur mit Liste geänderter Elemente, Abstand und Volumenänderung soweit bestimmbar. Jedes Ergebnis erneut prüfen. Kein Ausgabeerfolg bei ungeprüftem Rückfall.
* **0.2b**. Räumliche Suche wiederverwenden. Vorzeichenprädikate und Konstruktion der Schnittpunkte getrennt bewerten. Überlappende und koplanare Flächen zerlegen, gemeinsame Schnittgraphen herstellen, innen/außen klassifizieren, Oberflächen ausrichten und prüfen. Leere Menge als eigener Ergebnistyp. Vollständige Enthaltung und Hohlräume erfordern mehrere orientierte Hüllen. Bevel auf geometrischen Kanten mit nachvollziehbarer Grenzbreite testen. Vor der Methodenwahl Kandidaten mit denselben Gegenbeispielen vergleichen.
* **Eigene Folgeaufgaben**. Profilprüfung, planare Extrusion einschließlich Löchern, beliebige Spiegelebenen, geteilte Instanzen, Solidify mit Kollisionsprüfung und Subdivision auf definierter Käfigtopologie. Kopie und geometrische Vereinigung explizit unterscheiden.
* **Abnahme**. Identische, getrennte, verschachtelte, punkt-, kanten- und flächenberührende, koplanare und fast tangentiale Körper. Größenordnungen und Orientierungswechsel variieren. Eigenschaften wie `V(A ∪ B) + V(A ∩ B) = V(A) + V(B)`, Kommutativität wo zutreffend und Invarianz unter starren Transformationen. Jeder Fuzz-Fehler bekommt ein minimiertes reproduzierbares Beispiel.

## v0.3 · Sprache

Der [Abnahmeplan](plan-0.3.md) legt die Sollwerte fest. [Anleitung](../skills/theo/references/v3.md) und [Ergebnisse](ergebnisse-0.3.md) dokumentieren den lokalen Stand 0.3 einschließlich verketteter Mengenoperationen und asymmetrischer Fasen.

* Die Kurzform von v0.1 mit eindeutigen Operationen, benannten Parametern und Ausdruckswerten ausbauen. Varianten anhand echter Tokenzählung auf einem eigenen Aufgabenkorpus bewerten. Eine Versionsmarkierung und ein Migrationstest schützen die vorhandenen Kurzprogramme. Kein Kompatibilitätsversprechen für andere Sprachen.
* Lexer mit Byte- und Zeilenposition, Parser mit Quellenbereichen, Namensauflösung, Typen für Skalar, Vektor, Länge, Winkel, Körper und Liste. Fehler vor dem Ausführen teurer Operatoren melden.
* Strikt begrenzte Iteration und explizite Instanzen. Unveränderlicher Operationsgraph mit stabiler Reihenfolge, Budgets, Versionsmigration und optionaler Wiederverwendung reiner Teilergebnisse. Keine implizite Dateiausführung.
* Abnahme über äquivalente JSON-/DSL-Aufträge, Parser-Fuzzing, textgenaue Diagnosefälle und editierbare Kurzreferenz aus derselben Spezifikation. Zuverlässigkeit und Korrekturbedarf gemeinsam mit Tokens messen.

## v0.4 · Visualisierung

Der [Abnahmeplan](plan-0.4.md), die [Bildanleitung](../skills/theo/references/bilder.md), die [Berechnung](render.md) und die [Ergebnisse](ergebnisse-0.4.md) dokumentieren den CPU-Stand. Ein GPU-Backend bleibt eine spätere Option. Für 0.4 sind die folgenden Ziele maßgeblich.

* Lineare Farbwerte, Farbmanagement, metallisch-raues PBR, UV- und Eckattribute, prozedurale Texturen mit Seeds. glTF-Materialien, Kamera und Licht ergänzen.
* Erst deterministische CPU-Vorschau mit festen Kameras, Silhouetten-, Tiefen- und Normalenbildern. Später BVH, Pathtracing und optionales wgpu-Backend nach Messung von Durchsatz, Speicher und Startzeit.
* Abnahme über Referenzansichten, geometrisch erwartete Pixel, feste Seeds, tolerierte Bildabweichung und Energieerhaltung. Laufzeit bei gleicher Auflösung, Abtastung und Zielqualität messen.

## v0.5 · Agenten

Auf dem PC abgeschlossen. Der [vorab festgelegte Vertrag](plan-0.5.md), die [Anleitung](../skills/theo/references/agent.md) und die [Ergebnisse](ergebnisse-0.5.md) zeigen die Umsetzung der folgenden Ziele. Die Erfolgsraten gelten für definierte parametrische Aufträge. Ein unabhängiger Vergleich frei arbeitender Sprachmodelle und die allgemeinen Tokenziele bleiben offen.

* Versionierte Diagnosen mit betroffenen Elementen und erlaubten Änderungen, mehrere Ansichten, kompakte Differenzberichte, reproduzierbare Wiederaufnahme. Skill ausführen und seine Beispiele im Prozess testen.
* Korrekturschleife mit expliziten Zielbedingungen, Zeit-, Token- und Änderungsbudget. Nach jedem Schritt prüfen, Rückschritte verwerfen und bei Stagnation mit bestem gültigem Stand und offener Diagnose enden. Optionaler MCP-Adapter als eigener Prozess.
* Abnahme über feste Aufträge mit verdeckten Testfällen, Erfolgsraten beim ersten Versuch und innerhalb des Budgets, Abbrüche, effektive Tokenkosten und nachvollziehbare Änderungsprotokolle.

## v0.6 bis 1.0 · Spiele und Skalierung

Der [Abnahmeplan](plan-0.6-1.0.md) beschreibt die fünf Schritte bis 1.0. Der [Spieleexport 0.6](ergebnisse-0.6.md), die [Oberflächen von 0.7](ergebnisse-0.7.md), die [Generatoren von 0.8](ergebnisse-0.8.md), die [Szenen von 0.9](ergebnisse-0.9.md) und die [Schnittstelle der 1.0](cli.md) sind lokal geprüft.

* Erst Polygonbudgets, einfache Kollisionskörper, erhaltende Vereinfachung und LOD-Folgen. Dann UV-Nähte, Packen, Normalen/Tangenten, Instanzen, Vertex-Cache und Materialgrenzen.
* Seed-basierte Vegetation, kachelbare Landschaften und modulare Anschlussmaße. Tests auf Nahtfreiheit, stabile Anschlusspunkte, reproduzierbare Seeds und Speicher pro Instanz.
* Profile nach Größenklasse erheben. Parallelisierung nur bei gemessenem Nutzen mit fester Zusammenführungsreihenfolge. Vergleich mit Bob und Blender auf passenden Teilmengen erst nach [gemeinsamer Abnahme](benchmarks.md).

## v1.2 · Eigener Renderer auf CPU und GPU

Der [Vulkan-Pfad](gpu.md) beschleunigt Bildaufträge mit gemeinsam genutzten Netzen und hardwaregestützten Strahlen. Die neue Studiobeleuchtung, die Blende, die Materialschichten und die Tonkurve sind auch auf der CPU verfügbar. [Prüfung und Grenzen](ergebnisse-1.2.md).

## v1.3 · Wasser, indirektes Licht und Naturmaterialien

Die [Wassermühle](water.md) zeigt wandernde Wellen und Schaum, Lichtstrahlen im Dunst sowie Rinde und Blätter. Der Renderer verteilt Lichtproben bei Bedarf gleichmäßiger und kann einen Teil der Strahlen auf eine Öffnung ausrichten. [Messwerte und Grenzen](ergebnisse-1.3.md).
