# Rattle und Theo

**Forschungsnotiz vom 19. Dezember 2026**

## Welche Idee für Theo zählt

Vor dem ersten Schnitt soll feststehen, welche Flächen zu einem Körper gehören. Zwei Würfel, die sich nur eine Kante teilen, haben zusammen 16 m³ Volumen. Das gilt auch für zwei getrennte Würfel. Bei der Kantenberührung hätte eine zusammengeklebte Oberfläche an dieser Kante vier anliegende Flächen. Deshalb müssen ein Test und eine Schnittstelle neben dem Volumen auch die Art der Berührung, die Anzahl der Komponenten und die Orientierung der Hüllen erfassen.

Das ist die wichtigste Lehre aus Anthropics [Rattle](https://github.com/anthropics/rattle). In dieser Rust-ähnlichen Sprache beschreibt man Vor- und Nachbedingungen in der abhängigen Typentheorie AnTT. Ein Beweis bezieht sich auf den ausdrücklich formulierten Vertrag. Bei einer passenden Programmklasse reicht er von der Zwischendarstellung MIR über den Compiler bis zu den ausführbaren Bytes in einem Modell von Linux auf x86. Die Übersetzung des Quelltextes nach MIR, die Verträge selbst, der Beweisprüfer und die Annahmen über die Maschine bleiben zu beurteilen. Bei Fremdcode werden Verträge als Axiome vorausgesetzt und die Garantie endet bereits bei MIR. [Anthropics Beschreibung der Vertrauensbasis](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md)

## 3D als konkretes Beispiel

Der [Raytracer von Anthropic](https://github.com/anthropics/rattle/blob/main/rattle/examples/ray_tracer/README.md) trennt die mathematische Rendering-Gleichung, eine Spezifikation über reellen Zahlen mit explizitem Fehlerrahmen und zwei Gleitkomma-Implementierungen. Die optimierte Variante nutzt SIMD, eine räumliche Baumstruktur und Threads. Für Theo lässt sich daraus eine Prüfmethode ableiten. Die analytischen Werte für zwei Quader bleiben unverändert. Der Kernel konstruiert ein Dreiecksnetz. Die Prüfung misst dessen tatsächliche Geometrie und die Ausgabepräzision getrennt. Auch eine sehr kleine positive Wandstärke muss den Weg durch diese Schritte überstehen oder zu einer Diagnose führen.

Auch [Bobs Rattle-Kern](https://github.com/Bndrwe/bob/blob/05f67a6bb4106685649a57d5128fc05738cc3a2a/kernel/README.md) verdeutlicht die Reichweite einzelner Verträge. Er behandelt gültige Indizes, die Zuordnung gerichteter Kanten und den Aufbau des GLB-Containers. Ein Kantenvertrag allein erkennt etwa zwei geschlossene Fächer an derselben Ecke nicht. Er belegt auch keine geometrisch richtige Differenz zweier Körper. Für Theo bleiben die Prüfungen von Fächern, Selbstkontakten, Orientierung und Volumen unverzichtbar.

## Entscheidung für den PC

Theo behält seinen nativen Rust-Build für Windows. Rattle ist laut [Projektstatus](https://github.com/anthropics/rattle#rattle) eine ungewartete Forschungsvorschau mit bekannten Lücken. Die [Bauanleitung](https://github.com/anthropics/rattle/blob/main/rattle/README.md) nennt ausschließlich x86-64-Linux mit AVX2, Bazelisk und GCC. Für den Compilerbau nennt sie vier bis sechs Stunden bei zwölf Kernen und 32 GiB RAM. Der Modus `--unproved` gibt keine Beweisgarantien. Das Ziel kürzerer Debug-Builds belegt keinen Geschwindigkeitsvorteil für Theo.

Die Recherche umfasste die genannten Primärquellen. Rattle wurde weder installiert noch ausgeführt. Es floss kein Code aus Rattle oder Bob ein. Die Theo-Prüfungen sind reproduzierbare Tests. Ein formaler Beweis für Theo steht damit aus. Ein kleiner, abgetrennter Versuch zu gerichteten Kanten wäre später ein sinnvoller erster Kandidat, falls eine passende Linux-Umgebung und ein konkreter Beweisauftrag vorliegen.
