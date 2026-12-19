# Theo 0.2a auf dem Ryzen 9 7950X

**19. Dezember 2026 · Windows 11 26H2 (Build 26300) · 16 Kerne, 32 logische Prozessoren**

Der unveränderte Stand 0.2a baut mit Rust 1.100.1, Cargo 1.100.1, LLVM 23.1.5 und dem Ziel x86_64-pc-windows-msvc. Im Debug- und Release-Profil bestanden jeweils alle 95 Tests einschließlich der Dokumentationsbeispiele. Der Release-Build meldete `theo 0.2.0-alpha.1`. Die Kantenteilung lieferte 14 Dreiecke, die Reparatur vier Änderungen mit maximaler Verschiebung 0. Der Handwagen blieb mit 7.524 Dreiecken unter dem Limit von 8.000. Ein unabhängiges Auslesen der GLB-Indexzähler bestätigte die Dreieckszahl für 106 Teile.

## Messung

Fünf vollständige Durchläufe je Plattform. Auf dem PC lag die CPU-Auslastung während der Sekunde vor jedem Lauf zwischen 0,98 und 4,31 %. Die Cloud-Referenz lief unter Linux auf einem AMD EPYC 7763 mit einem Kontingent von vier CPUs. Beide Plattformen nutzten dieselbe Rust-Version, das Bench-Profil mit ThinLTO und denselben Messcode. Auf dem PC gab es keine zusätzlichen Compilerflags. Weder GPU noch CLI-Start oder Dateiexport gehen in die Messwerte ein.

Für jede Phase zählen drei Aufwärmblöcke und 31 Messblöcke pro Lauf. Die Tabelle zeigt den Median der fünf Laufmediane in Mikrosekunden. Der Faktor ist Cloudzeit geteilt durch PC-Zeit. Alle Läufe einschließlich des langsameren zweiten Cloud-Laufs bleiben enthalten.

| Geometrie | Phase | Cloud µs | PC µs | Faktor |
|---|---|---:|---:|---:|
| Würfel | Rohnetz prüfen | 7,179 | 4,241 | 1,69× |
| Würfel | Editor öffnen | 0,576 | 0,452 | 1,27× |
| Würfel | Öffnen, teilen, prüfen | 11,958 | 6,453 | 1,85× |
| Würfel | Kopieren, ausrichten, prüfen | 9,041 | 5,012 | 1,80× |
| Dünne Platte | Rohnetz prüfen | 7,064 | 4,009 | 1,76× |
| Dünne Platte | Editor öffnen | 0,573 | 0,441 | 1,30× |
| Dünne Platte | Öffnen, teilen, prüfen | 10,873 | 6,244 | 1,74× |
| Dünne Platte | Kopieren, ausrichten, prüfen | 9,988 | 5,008 | 1,99× |
| Rohr mit 64 Segmenten | Rohnetz prüfen | 938,590 | 439,850 | 2,13× |
| Rohr mit 64 Segmenten | Editor öffnen | 35,061 | 34,550 | 1,01× |
| Rohr mit 64 Segmenten | Öffnen, teilen, prüfen | 1.162,355 | 508,900 | 2,28× |
| Rohr mit 64 Segmenten | Kopieren, ausrichten, prüfen | 1.039,337 | 464,200 | 2,24× |
| Ikosaederkugel Stufe 3 | Rohnetz prüfen | 1.263,072 | 731,700 | 1,73× |
| Ikosaederkugel Stufe 3 | Editor öffnen | 99,369 | 81,275 | 1,22× |
| Ikosaederkugel Stufe 3 | Öffnen, teilen, prüfen | 1.682,581 | 881,400 | 1,91× |
| Ikosaederkugel Stufe 3 | Kopieren, ausrichten, prüfen | 1.641,835 | 865,600 | 1,90× |

## Durchsatz

Ein Block enthält 64 unabhängige Prüfungen einer Ikosaederkugel der Stufe 2. Die Messzeit schließt das Starten und Zusammenführen der Threads ein. Jede einzelne Hülle durchläuft die Prüfung seriell. Hier entspricht der Faktor dem PC-Durchsatz geteilt durch den Cloud-Durchsatz.

| Threads | Cloud pro s | PC pro s | PC-Spanne pro s | Faktor | PC relativ zu 1 Thread |
|---:|---:|---:|---:|---:|---:|
| 1 | 3.278 | 9.580 | 9.452–9.614 | 2,92× | 1,00× |
| 4 | 10.653 | 30.100 | 29.022–30.917 | 2,83× | 3,14× |
| 8 | – | 49.287 | 47.594–49.988 | – | 5,14× |
| 16 | – | 51.758 | 48.654–53.776 | – | 5,40× |
| 32 | – | 42.135 | 41.577–43.004 | – | 4,40× |

Bei diesem Arbeitsumfang erreichten 16 Threads den höchsten Median. Acht Threads lagen knapp dahinter. Für 32 Threads sank der Durchsatz in allen fünf Läufen gegenüber acht und 16 Threads. Diese Messung gilt für den konkreten Prüfblock. Andere Blockgrößen, langlebige Worker oder andere Netze können zu einer anderen Wahl führen.

Alle Mediane, 95. Perzentile und Durchsatzwerte wurden aus den Rohwerten nachgerechnet. Die drei Warm-ups sind im Messcode festgelegt und in den 31 Proben nicht enthalten. Die Messung vergleicht zwei Systeme mit unterschiedlichen Betriebssystemen und CPU-Kontingenten. Sie isoliert keinen einzelnen Hardwareeffekt.

[PC-Rohdaten und Umgebung](../benchmarks/v02a-pc) · [Unveränderte Cloud-Daten](../benchmarks/v02a) · [Messcode](../benches/topology.rs) · [Vorgehen](benchmarks.md)
