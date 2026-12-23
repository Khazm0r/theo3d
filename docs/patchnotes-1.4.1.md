# Theo3D 1.4.1 · Patch Notes

Dezember 2026 · [Änderungen auf Englisch](../CHANGELOG.md#141) · [Patch Notes 1.4.0](patchnotes-1.4.0.md)

Diese Version behebt Fehler aus 1.4.0. Neue Befehle gibt es nicht, deine Szenen funktionieren weiter.

## Möbel und Räume

* Möbel versperren keine halben Räume mehr. Regale stehen nicht mehr voreinander, Kisten und Teppiche überlappen sich nicht mehr.
* In Höhlen stehen Möbel auf dem unebenen Boden, statt darüber zu schweben.
* Haben zwei Häuser einen Raum mit demselben Namen, richtet `furnish Hall` beide ein. Vorher war es nur der letzte.
* Neben Treppen bleibt immer genug Platz, auch wenn dort eine Säule stand.

Räume, die du mit 1.4.0 eingerichtet hast, können deshalb an einigen Stellen etwas anders stehen.

## Häuser und Gelände

* Dächer von Fabriken und Raumstationen schließen an höhere Gebäude an und schneiden nicht mehr durch deren Fenster.
* Wege laufen nicht mehr gegen den Nachbarflügel, wenn der Keller breiter ist als das Haus.
* Die Wurzeln alter Eichen wachsen nicht mehr durch Hauswände.

## Licht

* Kellerlampen hängen weiter weg von der Treppenwand. Sie wird nicht mehr weiß überstrahlt.
* `lighting golden_morning` wirft keinen runden Lichtfleck mehr auf Häuser und Landschaften. Mit `shaft=true` bekommst du den Lichtstrahl weiterhin.

## Prüfung

* Theo meldet jetzt mit Namen, wenn zwei Häuser ineinander stehen.
* Der Vergleich zweier Rechner mit `doctor --against` meldet wieder `"ok":true`, wenn alles passt. Bei 1.4.0 kam wegen einer falsch gespeicherten Referenz immer `false`.
* Falsche Hinweise zu engen Stellen, zu Dingen auf Brettern und zu bemalten Böden sind weg.

## Bekannte Grenzen

* Metall und helle Wände im Schatten wirken in Godot dunkler als in Theo, weil Godot dort kein zurückgeworfenes Licht berechnet.
* Beim allerersten Start kann es in Godot kurz haken, während die Oberflächen vorbereitet werden.
