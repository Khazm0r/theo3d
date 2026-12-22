# Theo3D 1.3.6 · Patch Notes

22. Dezember 2026 · [Änderungen auf Englisch](../CHANGELOG.md#136) · [Patch Notes 1.3.5](patchnotes-1.3.5.md)

## Theo misst die Größe nach

Ein Konzeptbild hat keinen Maßstab. Eine KI baut deshalb aus einer Halle leicht ein kleines Zimmer. Ab jetzt schreibt sie vor dem Modellieren auf, wie groß der Ort sein soll:

```text
plan room 24,60,18 eye=1.7 layers=12,30
gauge Door door
```

Das ist eine Halle mit 24 m Breite, 60 m Tiefe und 18 m Höhe, gesehen aus 1,7 m Höhe. Für offenes Gelände gibt es `plan area 40,40`. Theo misst die fertige Szene und meldet falsche Maße, einen leeren Hintergrund und Modelle, die zu groß oder zu klein sind.

Mit `--review` entstehen drei weitere Bilder: die Hauptansicht mit 1,8 m großen Figuren, ein Grundriss in Metern und ein Blick aus Augenhöhe.

![Der Hof mit zwei orangen Vergleichsfiguren in 20 und 31 Metern Entfernung](1.3.6/court-scale.png)

Die Figuren stehen nur in den Prüfbildern. Theo vergleicht die Szene mit dem Plan. Ob der Plan zum Konzeptbild passt, muss weiterhin die KI einschätzen und bei Zweifeln nachfragen. [Anleitung (englisch)](areas.md#plan-the-space-first)

## Kürzer schreiben

- `unit cm` erlaubt Maße in Zentimetern.
- Positionen dürfen die Höhe 0 weglassen, zum Beispiel `put lamp 3,3`.
- Fertige Bauteile aus dem Katalog lassen sich ohne vorherige Definition platzieren.
- `studio` und `light` nehmen einfache Angaben wie `power=5` statt JSON an.
- In der Kurzsprache für Einzelmodelle verteilt `!12^ry30@z5` aufrechte Kopien im Kreis, zum Beispiel die Gondeln eines Riesenrads.

## Figuren aus Anima in Godot

`actor` stellt eine animierte Figur in die Szene, `walk` lässt sie gehen. Der Export für Godot 4 enthält dann einen Knoten `Actors`, der die Bewegung selbst abspielt und die Figur danach an dein Spiel übergibt. Es ist kein Plugin nötig. Du brauchst dafür Node.js und eine Anima-Laufzeit. [Anleitung (englisch)](theoscript.md#figures-from-anima)

## Hinweise beim Modellieren

Theo nennt unter `hints` kleine Baufehler mit Zeile und Abstand: schwebende Teile, schmale Lücken, Efeu neben der Wand und Wurzeln, die durch einen Stein laufen. Die Hinweise ändern nichts am Export. [Alle Hinweise (englisch)](theoscript.md#hints)

## Aufgeräumt

Das [README](../README.de.md) ist kürzer und hat ein eigenes Kapitel für TheoScript. Die ausführlichen Beispiele stehen jetzt im [Rundgang](rundgang.md).

## Aktualisieren

```sh
git pull
cargo install --locked --path .
theo info --check
```

`theo` muss `1.3.6` melden, `check.plan` muss wahr sein. Vorhandene Skripte und Sammlungen funktionieren weiter. Skripte mit den neuen Zeilen `plan` und `gauge` brauchen auf jedem Rechner Version 1.3.6. Mit `python tools/theo.py doctor -o Abgleich01 --against docs/1.3.6/doctor.json` vergleichst du deinen Rechner mit der [Referenz](1.3.6/doctor.json).
