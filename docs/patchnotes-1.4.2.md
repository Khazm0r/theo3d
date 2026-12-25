# Theo3D 1.4.2 · Patch Notes

Dezember 2026 · [Änderungen auf Englisch](../CHANGELOG.md#142) · [Patch Notes 1.4.1](patchnotes-1.4.1.md)

Diese Version macht schöner, was mit 1.4.0 dazugekommen ist. Deine Szenen funktionieren weiter. Räume mit `furnish=` sehen nach dem Update aber anders aus, am meisten die in Raumstationen.

## Räume und Möbel

* **Badezimmer:** `furnish=bath` stellt Wanne, Waschtisch mit Spiegel, Handtücher und Eimer auf, in allen elf Stilen. In Raumstationen gibt es Duschen. Große Räume werden zum Badehaus mit Becken. Heißt ein Raum „Bad“, „Badezimmer“ oder „Therme“, macht `furnish=auto` das von allein.
* **Küchen** wirken bewohnt: Der Arbeitstisch steht am Feuer, Vorräte stehen zusammen, auf den Tischen stehen Tellerstapel, Krüge und Schalen. Große Küchen haben eine zweite Feuerstelle.
* **Regale** passen zum Raum: Bücher im Arbeitszimmer, Geschirr in der Küche, Wein und Käse im Keller, Werkzeug in der Werkstatt, Wäsche im Schlafzimmer.
* **Raumstationen** sind eingerichtet wie an Bord, mit Kontrollpulten, Computern, Kojen und beschrifteter Fracht. Der größte Raum ohne eigene Angabe wird zur Kommandozentrale.
* Pfannenbretter hängen nur noch an ebenen Wänden, und der Thron schaut zum Eingang.

## Häuser

* Treppen haben Seitenwände im Stil des Hauses statt kahler Flächen. Sieben Stile haben ein eigenes Geländer.
* Treppen in kleinere Räume stehen eher an der Wand und nicht mehr mitten im Weg, wenn dort Platz ist.
* In Zwergenhallen leuchten Glutschalen in den dunklen Ecken. Mit `lamps=0` bleiben sie weg.
* In der Unterwelt stechen die Rippen aus dem Keller nicht mehr durch den Boden darüber.

## Oberflächen und Leistung

* Stein hat aus der Nähe feine Körnung statt verwaschener Dellen.
* Metall fängt das Licht seiner Umgebung ein. Eisen ist nicht mehr fast schwarz.
* Elfenräume haben 25 bis 33 % weniger Dreiecke, Raumstationen rund 24 %, viele Möbel 6 bis 10 %.

## Bekannte Grenzen

* Oberflächen, die mit `bake=` fest in Bilder gerechnet werden, bekommen den neuen Metallglanz nicht. Er hängt davon ab, von wo du schaust.
* Beim allerersten Start kann es in Godot kurz haken, während die Oberflächen vorbereitet werden.
