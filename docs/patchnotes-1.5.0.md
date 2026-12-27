# Theo3D 1.5.0 · Patch Notes

Dezember 2026 · [Änderungen auf Englisch](../CHANGELOG.md#150) · [Patch Notes 1.4.3](patchnotes-1.4.3.md)

Das bisher größte Update: Theo baut jetzt ganze Orte, in denen man leben, kämpfen und etwas entdecken kann.

![Ein Dorf mit Feldern zwischen einer Burgruine auf dem Hügel und dem Meer](1.5.0/village.png)

## Dörfer und Städte

* `village Aubach houses=20` baut ein ganzes Dorf: Straßen, eingerichtete Häuser, Markt, Kirche mit Friedhof, Gärten, Höfe und Felder.
* `town` baut eine Stadt mit Kopfsteinpflaster, Rathaus, Seitenstraßen und Stadtmauer mit Toren.
* Theo sagt dir, was es bauen konnte und wofür kein Platz war.

## Mauern und Ruinen

* `barrier` zieht Mauern, Zäune, Palisaden und Hecken entlang von Punkten. Wo ein Weg kreuzt, kommt ein Tor hinein.
* `ruin=0..1` lässt Mauern, Hallen, Häuser und Türme verfallen, von leicht beschädigt bis fast weg.
* In Ruinen stürzen Böden, Treppen und Möbel gemeinsam ein. Theo sagt dir, welche Räume verloren sind.

## Dungeons und Türme

* `dungeon style=stone rooms=12` baut einen ganzen Dungeon in einer Zeile.
* Dungeons bleiben auch unter Hügeln und neben Burgen ganz unter der Erde. Reicht der Platz nicht, sagt Theo, welche Zeile das Problem ist.
* Der Eingang passt zur Umgebung: Haus, Treppe, Gewölbe, Bogen, Grab oder Hügelgrab.
* Runde Räume und Türme mit Wendeltreppen, die man hinaufgehen kann.
* Neue Möbel für Grüfte, Schreine und Gefängniszellen.

## Neue Landschaften

* Wüste, Sumpf, Küste und Vulkan, jede mit eigenem Boden, eigenen Pflanzen, Licht und Himmel.
* Die Küste hat geschlossene Klippen, begehbaren Strand und vom Wind gebogene Bäume.
* `hill` hebt einen Hügel oder senkt eine Mulde. Alles, was danach kommt, steht darauf, zum Beispiel eine Burg.
* Lava für Seen und Flüsse.

## Wälder und Pflanzen

* Fichte, Kiefer, Eiche, Buche und Linde, mit Jahreszeiten, Schnee und Wind.
* Bäume halten Abstand voneinander, von Felsen und von Zäunen. Mit `groves=` wachsen sie in Gruppen wie in einem echten Wald.
* Büsche, Farne, Blumen, Palmen, Birken, Weiden, Kakteen, Schilf, Pilze, Gemüse und mehr.
* `field` legt Felder mit Weizen, Mais, Wein und anderem an.
* Das Gras flimmert in der Ferne weniger.

## Wege

* Pflaster, Steinplatten, Trittsteine, Bretter und Kies, auf Wunsch mit Randsteinen, Fahrspuren und Abnutzung.

## Dinge zum Benutzen

* Türen, Truhen, Lampen, Feuer, Sitze und Betten, die ein Spiel in Godot benutzen kann.
* Türen gibt es passend zu allen elf Baustilen.

## Plätze für dein Spiel

* `marks` findet erreichbare Plätze für Start, Gegner, Lager, Schätze und Rast, dazu Laufwege.
* In Dungeons bekommt jeder Raum zuerst einen Gegner, der Eingang bleibt ruhig, und am Ziel liegt ein Schatz.

## Theo denkt mit

* Theo meldet Dinge am falschen Ort, zum Beispiel einen Grabstein im Schlafzimmer oder ein Bett im Freien. Mit `odd=true` bleibt es so, wenn du es willst.
* Es meldet auch Türen, die anstoßen oder den Weg versperren.
* Es warnt, wenn Pflanzen unter der Erde stecken, Bäume in der Luft hängen, Keller unter Wasser stehen oder ein Hügel zu steil zum Hinaufgehen ist.

## Größer und schneller

* Mehrere Gebiete lassen sich zu einer Welt verbinden und werden beim Laufen nachgeladen.
* Nach einer Änderung wird nur neu gebaut, was sich geändert hat.
* Eine Welt mit 1000 x 1000 Metern, Dorf, Burgruine, Dungeon und Wäldern ist in etwa 14 Sekunden fertig für Godot (Ryzen 9 7950X).
* Dorfstraßen und weite Wälder laufen in Godot flüssiger.
* In der Ferne siehst du hinter den Fenstern beleuchtete Zimmer statt dunkler Löcher.

## Bekannte Grenzen

* Tore in Mauern und Zäunen lassen sich noch nicht öffnen, Fensterläden noch nicht bewegen.
* Boden und Gras gehen über die Grenze zwischen zwei Gebieten nur weiter, wenn beide gleich eingestellt sind. Wege, Gebäude und Seen gehören immer zu einem Gebiet.
* Durch Schutt in Gebäuderuinen kann man hindurchlaufen.
