# Theo3D 1.3.7 mit Modellbibliothek

Du kannst dein eigenes Konzeptbild verwenden. Die neutrale Bibliothek enthält nur zwei Beispiele, eine Leuchte und eine Armillarsphäre. Eigene Sammlungen tauschst du später als einzelne `.thlib`-Dateien aus.

## Erster Start

1. Entpacke die ZIP in einen eigenen Ordner. Öffne den Ordner mit `Cargo.toml`, `AGENTS.md` und `tools` in Codex oder Claude. Lege für deine privaten Entwürfe einen eigenen Ordner außerhalb der Quellen an.
2. Benötigt werden Python ab 3.10, Rust mit Cargo ab 1.85 und ein nativer Linker. Unter Windows eignet sich die C++-Buildumgebung mit Windows SDK. Beim ersten Start lädt Cargo gegebenenfalls Abhängigkeiten und baut Theo. Der Quellstand enthält kein fertiges Programm. Ohne Rust geht es mit einem [fertigen Download](README.de.md#herunterladen).
3. Gib deinem Agenten den folgenden Auftrag oder führe die Befehle selbst aus. Nutze bei einem weiteren Versuch neue Ausgabeordner.

> Lies AGENTS.md und docs/library.md. Arbeite mit dem Projektstarter aus diesem Ordner. Prüfe mit doctor die mitgelieferte Referenz. Melde mir die source_id und ob library sowie brief funktionieren. Prüfe examples/library/sun.thlib und erstelle aus examples/library/terrace.ths die beiden Prüfbilder mit Fokus auf Dial. Lies zuerst review.short.json. Öffne beide Bilder und vergleiche sie mit docs/1.3.5/terrace.png. Bewahre eigene freigegebene Bauteile später in einer neuen lokalen Bibliotheksfassung auf. Keine automatische Weitergabe.

```sh
python tools/theo.py doctor -o Abgleich01 --against docs/1.3.7/doctor.json
python tools/theo.py info --check
python tools/theo.py library check examples/library/sun.thlib
python tools/theo.py script examples/library/terrace.ths --library sun=examples/library/sun.thlib -o Terrasse01 --review --brief --focus Dial --device auto
```

Erwartet werden `source_id` `9ada606d1add5641`, `check.library` und `check.brief` auf `true`, zwei geprüfte Bibliothekseinträge und zwölf Instanzen in der Terrasse. Eine ältere Theo-Version kann diese Befehle nicht kennen. Verwende deshalb `python tools/theo.py` direkt in diesem Ordner. Die Vorschau im Paket hat mehr Samples als die kurze Prüfung. Zwischen Grafikkarten sind kleine Bildabweichungen möglich.

## Die erste einzelne Datei zum Teilen

```sh
python tools/theo.py library merge examples/library/sun.thlib --only Beacon -o Leuchte.thlib
python tools/theo.py library list Leuchte.thlib --details
python tools/theo.py library check Leuchte.thlib
```

Die Datei `Leuchte.thlib` enthält die Leuchte. Der andere Agent kann sie mit `--library gast=Leuchte.thlib` laden und nach `world Hof` zum Beispiel `use gast:Beacon at=0,0,0 p.height=2` schreiben. Die Datei enthält die Modellbauanweisungen. Prüfe vor dem Weitergeben immer die ausgewählten Namen und den Inhalt.

[Eigene Modelle ergänzen, Sammlungen verbinden und Berichte lesen](docs/library.md) · [Patch Notes](docs/patchnotes-1.3.7.md) · [Zwei Rechner abgleichen](docs/abgleich.md)
