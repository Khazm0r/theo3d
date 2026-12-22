# Theo3D 1.3.7 · Patch Notes

22. Dezember 2026 · [Änderungen auf Englisch](../CHANGELOG.md#137) · [Patch Notes 1.3.6](patchnotes-1.3.6.md)

## Herunterladen, entpacken, loslegen

Theo gibt es jetzt als fertigen Download für Windows, macOS und Linux. Du brauchst dafür weder Rust noch einen Compiler. Entpacke die Datei und öffne den Ordner in Codex oder Claude, oder starte Theo selbst. [Anleitung](../README.de.md#herunterladen)

Die Programme sind nicht mit einem bezahlten Zertifikat signiert. Windows und macOS fragen deshalb beim ersten Start nach.

## Große Räume in einer Zeile

```text
world Halle seed=1907
hall 14,34,10 style=castle
lighting golden_morning shaft=false
```

Du nennst Breite, Tiefe und Höhe, Theo baut den Raum dazu. Neben `hall` gibt es `cave` für Höhlen, `canyon` für Schluchten und `landscape` für weite Landschaften. Mit `style` bekommt der Raum seinen Charakter:

- Hallen: `stone` (Stein), `castle` (Burg), `temple` (Tempel), `industrial` (Fabrik), `timber` (Holzhalle), `elven` (Elfen), `dwarven` (Zwerge), `desert` (Wüstenpalast), `station` (Raumstation), `nordic` (nordisch) und `underworld` (Unterwelt)
- Höhlen und Schluchten: `rock` (Fels), `ice` (Eis), `lava`, `moss` (Moos), `sandstone` (Sandstein), `limestone` (Kalkstein), `dune` (rote Wüste), `crystal` (Kristall) und `abyss` (Unterwelt)

![Zehn Hallen von der Burg bis zur Unterwelt, eine Kristallhöhle und eine rote Schlucht, jeweils aus einer Zeile gebaut](1.3.7/halls.png)

Der freie Platz im Raum bleibt in jedem Stil so groß wie angegeben. [Alle Einstellungen (englisch)](areas.md#large-spaces-in-one-line)

## Platzieren ohne Rechnen

```text
put Jug on=Table
put Crate right=Crate gap=.1
```

Der Krug steht auf dem Tisch, die Kiste mit 10 cm Abstand neben der anderen. Theo misst dafür die echten Modelle, auch wenn sie gedreht oder verkleinert sind. Es gibt `right`, `left`, `front`, `behind`, `on` und `under`.

`grid` stellt Kopien in Reihen auf, `ring` im Kreis. `repeat 3 by=3.2,0` bis `end` wiederholt eine ganze Gruppe, zum Beispiel einen Tisch mit Hockern und Krug. [Beispiel Marktplatz](../examples/script/market.ths) · [Anleitung (englisch)](theoscript.md#beside-another-copy)

## Mit dem Konzeptbild vergleichen

`--review --concept BILD` legt dein Konzeptbild neben das Ergebnis. Du siehst beide Umrisse übereinander, die Unterschiede im Licht und eine kurze Liste der auffälligsten Stellen. `python tools/theo.py godot` macht dasselbe mit einem Bild aus Godot. [Anleitung (englisch)](concept.md)

Theo erkennt dabei keine Gegenstände. Die Liste zeigt, wo du hinsehen solltest, sie ist keine Note.

## Schönerer Fels, auch in Godot

Fels ist feiner und weicher geformt. Säulen und Zapfen in Höhlen haben Rillen und Beulen statt glatter Kanten.

In Höhlen und Schluchten bleibt mehr vom sichtbaren Boden begehbar, vor allem in den Ecken. Berge beginnen mit einer steilen Felskante, genau dort, wo man stehen bleibt. Ziegelwände sehen auch aus der Ferne sauber aus.

Stein, Erde, Rinde und rostiges Metall behalten in Godot ihre feine Struktur. Bisher kam dort nur die einfache Farbe an. Die Struktur erscheint kurz nach dem Start. Sie kostet auf einer RTX 4080 SUPER in 2560 × 1440 rund 0,1 ms je Bild. Mit `surfaces = false` am Weltknoten schaltest du das ab.

## Aktualisieren

Neuen Download entpacken oder im Quellordner:

```sh
git pull
cargo install --locked --path .
theo info --check
```

`theo` muss `1.3.7` melden. Vorhandene Skripte und Sammlungen funktionieren weiter. Skripte mit den neuen Zeilen brauchen auf jedem Rechner Version 1.3.7. Mit `python tools/theo.py doctor -o Abgleich01 --against docs/1.3.7/doctor.json` vergleichst du deinen Rechner mit der [Referenz](1.3.7/doctor.json).
