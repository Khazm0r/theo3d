# Theo3D 1.4.0 · Patch Notes

23. Dezember 2026 · [Änderungen auf Englisch](../CHANGELOG.md#140) · [Patch Notes 1.3.7](patchnotes-1.3.7.md)

Aus einzelnen Hallen werden ganze Häuser: mit mehreren Räumen, Möbeln, Licht und einer Landschaft drumherum.

![Eine nordische Schmiede, ein Gasthaus aus Fachwerk und ein Steinhaus hinter einem See, durch Wege verbunden](1.4.0/lakeside.png)

[Dieser Weiler](../examples/script/lakeside.ths) besteht aus 26 Zeilen Text. Alle drei Häuser sind eingerichtet und begehbar.

## Räume werden zu Gebäuden

```text
world Gasthaus seed=4
building Inn style=timber furnish=auto
  room Hall 9,11,4
  room Kitchen 6,7,3 right=Hall
  room Attic 7,8,3 above=Hall
end
```

Du nennst die Räume, ihre Größe und wo sie liegen: rechts, links, davor, dahinter, darüber oder darunter. Wände, Durchgänge und Treppen baut Theo dazu. Mit `corridor` verbindest du Räume, die weiter auseinanderliegen. [Anleitung (englisch)](areas.md#rooms-that-belong-together)

## Elf Stile, innen und außen

Gebäude haben jetzt Fassaden, Dächer und Eingänge. Das gilt für alle elf Stile: Steinhaus, Burg, Tempel, Fabrik, Fachwerk, Elfen, Zwerge, Wüste, Raumstation, nordisch und Unterwelt. Jeder Raum darf einen eigenen Stil haben, zum Beispiel ein Zwergenkeller unter einer Burg.

## Dein eigener Stil

```text
style Frost from=castle palette=9fb2bd,6a4a34,2c4a66 lamp=eaf2ff
```

Eine Zeile macht aus einem fertigen Stil deinen eigenen, mit deinen Farben für Wände, Holz, Stoff und Licht. Hallen, Häuser, Höhlen und Möbel passen dann zusammen. Du kannst Stile als Datei speichern und weitergeben. [Anleitung (englisch)](areas.md#your-own-style)

![Drei eigene Stile: Jade und schwarzer Lack, ein Palast unter dem Meer, eine Raumstation aus Nussholz](atelier/own-styles.png)

## Einrichten mit einem Wort

`furnish=tavern` macht aus einem leeren Raum eine Schankstube. Es gibt auch Küche, Schlafzimmer, Bibliothek, Werkstatt, Schatzkammer, Lager und mehr. Mit `furnish=auto` entscheidet Theo nach dem Namen und der Größe des Raums.

Türen, Treppen und Sitzplätze bleiben erreichbar. Die 33 Möbel und Gegenstände gibt es in jedem Stil, und du kannst sie auch einzeln aufstellen. [Anleitung (englisch)](areas.md#furnish-a-room)

![Zwölf Arten von Räumen, jeder in einem passenden Stil](1.4.0/furnish.png)

## Lampen leuchten in Godot

Kerzen, Kamine und Laternen leuchten jetzt auch im Spiel und flackern ruhig. Bisher war das Licht nur in Theos eigenen Bildern zu sehen. Theo schaltet die wichtigsten Lampen in deiner Nähe ein, damit es flüssig bleibt. Auf Handys leuchten weniger Lampen gleichzeitig, große Säle sind dort dunkler. [Anleitung (englisch)](areas.md#lamps-in-the-game)

## Oberflächen mit Spuren

Holz hat Maserung, Marmor Adern, Putz Flecken. Dazu kommen Fliesen, Dielen, Beton, Metall, Stoff und mehr. `age=.5` lässt ein Material altern: abgeriebene Kanten, Schmutz, Rost, Staub und Risse. In Godot ist das vom ersten Bild an da. [Anleitung (englisch)](surfaces.md#patterns-and-traces-of-use)

![Zwölf Oberflächen an Wand, Würfel und Kugel, von weitem und aus der Nähe](1.4.0/surfaces.png)

## Große Gebäude im Gelände

Ein Haus steht von selbst richtig in der Landschaft. Der Boden wird darunter eben, Keller gehen in die Erde, und ein Weg führt bis zur Tür. Welten dürfen viel größer werden, eine Burg mit 160 Räumen passt in ein Skript.

Theo prüft das Ergebnis bei jedem Bauen: Ist jeder Raum erreichbar? Ist ein Durchgang zu eng? Fehlt irgendwo Licht, schwebt etwas in der Luft? Zu jedem Fund nennt Theo die Zeile und einen Vorschlag. Mit `python tools/theo.py walk` läuft außerdem eine Figur in Godot durch alle Räume und macht Bilder davon. [Anleitung (englisch)](check.md)

## Wasser mit Ufern

`lake 26,20` gräbt einen See mit Ufer, Steinen und Schilf. Es gibt auch Teiche, Meer, Kanäle, Becken und Flüsse mit Wasserfällen. In Godot bewegt sich das Wasser, mit Strömung, Schaum und Gischt. [Anleitung (englisch)](areas.md#water-in-one-line)

## Böden, Wege und Gras

Wiese, Wald, Sand, Schnee, Moor, Pflaster und sechs weitere Böden gehen weich ineinander über. Dazu wachsen Gras und Blumen, die sich in Godot im Wind bewegen. Mit `path` legst du Wege aus Erde, Kies, Kopfstein, Platten oder Holzbohlen. [Anleitung (englisch)](world.md#grounds-with-soils-and-grass)

## Was noch nicht so gut ist

- **Dächer von Fabrik und Raumstation** lehnen sich nicht an höhere Nachbarräume an. Bei Burg, Steinhaus, Fachwerk, Elfen und nordischen Häusern passen sie sich an.
- **Treppengeländer** sind in mehreren Stilen noch schlicht.
- **Elfen, Wüste und Unterwelt sind aufwendig.** Ein kleines Elfenhaus mit vier Räumen hat rund 900.000 Dreiecke, ein Steinhaus rund 190.000. Raumstationen bestehen aus besonders vielen Einzelteilen. Für schwache Geräte sind andere Stile besser.
- **Räume der Raumstation** wirken noch recht leer.
- **Die Prüfung findet nicht alles.** Eine leere Liste ist kein Beweis, sieh dir die Bilder trotzdem an.

## Aktualisieren

Den fertigen Download gibt es nur für Windows. Neuen Download entpacken oder im Quellordner:

```sh
git pull
cargo install --locked --path .
theo info --check
```

`theo` muss `1.4.0` melden. Vorhandene Skripte und Sammlungen funktionieren weiter. Zwei Dinge ändern sich:

- Hallen sehen durch die neuen Oberflächen anders aus. Ihre Größe bleibt gleich.
- Godot-Exporte enthalten jetzt die Lampen deiner Szene. Mit `--no-lights` lässt du sie weg.

Skripte mit den neuen Zeilen brauchen auf jedem Rechner Version 1.4.0. Mit `python tools/theo.py doctor -o Abgleich01 --against docs/1.4.0/doctor.json` vergleichst du deinen Rechner mit der [Referenz](1.4.0/doctor.json).
