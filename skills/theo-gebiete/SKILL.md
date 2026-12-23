---
name: theo-gebiete
description: Erstellt und verbessert begehbare 3D-Spielgebiete mit Theo, etwa Dörfer, Wälder, Dungeons und Gewässer. Verwende diesen Skill für den Abgleich mit Konzeptbildern, räumlichen Aufbau, zusammenpassende Baugruppen, natürliche Verteilung, Materialkarten, Licht, Wasser, Detailstufen und die Kontrolle im Spiel. Enthält eigenständige Beispiele für Theo 1.3.5 und den optionalen Godot-Export.
---

# Spielgebiete mit Theo bauen

Bei vorhandenen [Modellbibliotheken](../../docs/library.md) zuerst `library check DATEI.thlib` und eine gezielte Suche mit `library list DATEI.thlib --find NAME --details` ausführen. `--library kit=DATEI.thlib` bei jeder Prüfung und jedem Export mitgeben. Nutze `use kit:Name as=Alias` mit passenden Maßen und Farben. Nach `--review --brief` zuerst `review.short.json` und beide Bilder ansehen. Freigegebene eigene Bauteile per `library save --base ALT.thlib --only NEU` in einer neuen Fassung sammeln. Private Bibliotheken nur auf ausdrücklichen Wunsch versenden.

Für Hallen, Höhlen, Schluchten und offenes Land zuerst `hall`, `cave`, `canyon` und `landscape` versuchen, bei Hallen und Fels mit passendem `style=`. Sie bauen in einer Zeile einen begehbaren Raum in der genannten Größe. Eigene Modelle mit `put NAME on=ANDERES` oder `right=ANDERES gap=.1` anstellen, statt Höhen und Abstände auszurechnen. Werte in `theo spec areas` und `docs/areas.md`.

Für den Überblick zu 1.4.0 und die Referenz zum Gegenprüfen stehen die [Patch Notes](../../docs/patchnotes-1.4.0.md) bereit.

Arbeite vom Blick des Spielers aus. Baue zuerst einen zusammenhängenden Ausschnitt vom Ankunftspunkt bis zum ersten Ziel. Zeige den Weg, seinen Maßstab und einen Ort, an dem sich die Erkundung lohnt. Vergrößere das Gebiet, sobald dieser Ausschnitt aus beiden Laufrichtungen überzeugt. Bei einer gezielten Korrektur bearbeite nur den betroffenen Bereich und seine Anschlüsse.

## 1. Auftrag und Werkzeuge klären

- Verwende im Quellordner `python tools/theo.py doctor -o Abgleich01` in einem neuen Ordner und den Stand aus `python tools/theo.py path`. Bei zwei Rechnern vergleiche die Berichte nach `docs/abgleich.md`. Prüfe `check.areas`, `source_id` und `theo spec areas`. Im [Glockenhof](../../examples/script/court.ths) findest du kurze Bauteilgruppen. Wähle `quality hero` für die Feinarbeit. Passe Geometrie und Platzierung an das konkrete Konzept an. Öffne beide Bilder aus `--review --focus MODELLNAME` und lies `review.json`. Behebe verdeckte oder grobe Hauptmotive. Prüfe in Godot das Spiel und die separate Szene aus `--godot-stage`.
- Lies die Projektregeln, öffne das Konzeptbild und prüfe eine vorhandene Szene samt Kamera, Spielermaßen, Materialien und Exportweg. Übernimm bestehende Bauverfahren, wenn sie passen. Bei einer Überarbeitung sichere ein Vergleichsbild und arbeite an den editierbaren Quellen.
- Starte `theo info --check`. Lies `theo` als Programmversion und `check.ok` als Selbsttest. Für Strömung prüfe auch `check.flow`. Die Beispiele verwenden Theo 1.4.0. Das JSON-Feld `"v":1` bezeichnet das Datenformat. Fehlt der Befehl, suche zuerst die Projektversion. Im Theo-Quellrepo lässt sich die CLI mit `cargo build --release --locked` bauen.
- Prüfe bei Bedarf `theo spec generate game atlas world`, `theo spec b ops bevel` und `theo spec image camera paint light texture`. Nutze die Felder der installierten Version. In einem Theo-Checkout zeigen `examples/world/hamlet.json` und `examples/world/brook.json` vollständige Szenen. Die Beispiele unten brauchen nur die CLI.
- Arbeite in Metern, mit Z nach oben und Winkeln in Grad. Lege Weltursprung, Wasserstand und Bodenhöhe fest. Speichere Quellen als UTF-8, verwende Dezimalpunkte, feste Seeds pro Baugruppe und einen neuen Ausgabeordner pro Stand.

Prüfe `check.nature` und `check.meshopt` beim lokalen Selbsttest. Für kompakte Gebiete starte mit `theo spec script nature` und `examples/script/brook.ths`. Platziere Felsen zuerst und führe im selben Modell `root ... forks=5 around=auto` und `brook ... rocks=auto` aus. Bei `impact=auto` kommt der Wasserfall vor dem aufnehmenden Bach. Kontrolliere die Kontaktstellen und `bake=auto` an Nahaufnahmen. `--draft` überspringt das automatische Backen. Prüfe den vollständigen Export noch einmal. Verwende `--meshopt` nur mit einem passenden Leser. Godot erhält den regulären Dreidateienexport. Weitere Beispiele stehen in `docs/nature.md` und `docs/lokal.md`.

## 2. Die Komposition in 3D übertragen

1. Notiere für die Hauptansicht Horizonthöhe, Blickrichtung und drei markante Punkte als Bildanteile von links und oben. Bei einer Mühle eignen sich Radnabe, Dachfirst und die Stelle, an der der Weg das Wasser überquert. Bestimme aus Tür, Figur oder Stufenhöhe den Maßstab. Ohne Vorlage formuliere kurz deine Annahmen.
2. Sperre Seitenverhältnis, Kameraposition, Ziel und Sichtfeld für den Vergleich. In `theo world` steht das Auge in `view`, die Blickrichtung ergibt sich aus `camera.target` im Lichtprofil. Lege zusätzlich einen Rückblick und eine Nahansicht an einem wichtigen Anschluss fest.
3. Setze Gelände, Hauptsilhouette, Weg und große Freiräume mit einfachen Körpern. Rahme den Vordergrund sparsam, halte die Mittelzone lesbar und staffle den Hintergrund nach Höhe und Helligkeit. Vergleiche das Bild verkleinert. Ist der Turm zu klein, prüfe erst Kamera, Entfernung und Maße. Mehr Fenster lösen das Problem nicht.
4. Öffne nach jedem Durchgang die gerenderten Bilder. Benenne die größte sichtbare Abweichung, ändere gezielt ihre Ursache und rendere mit denselben Einstellungen erneut. Prüfe den Rückweg auf verdeckte Ziele, kahle Rückseiten und sichtbare Geländekanten. Halte die bessere Version fest. Ein erfolgreicher CLI-Aufruf allein genügt für die visuelle Abnahme nicht.

## 3. Ein zusammenhängendes Gebiet konstruieren

- **Anschlüsse zuerst.** Definiere die Mittellinie eines Weges mit Breite und Höhe. Leite Belag, Rand, Treppen, Geländer und Laufboden aus denselben Punkten ab. Setze ein Brückenende und den anschließenden Absatz auf dieselbe Höhe. Prüfe Stützen an allen Auflagepunkten. Bei Kurven kontrolliere die Innenkante auf Überschneidungen.
- **Bauteile nach Funktion trennen.** Verwende `program` für einfache Module, `model` für präzise Profile und `recipe` für Generatoren. Erzeuge bei komplexen Orten über ein kleines Skript benannte Baugruppen aus gemeinsamen Maßen. Trenne Tragwerk, bewegliche Teile, Wasser, Bewuchs und Kollision. Ein Rad braucht einen definierten Drehpunkt, zwei passende Lager und Platz für die Schaufeln.
- **Details aus der Nutzung ableiten.** Gib Dächern Überstand und Stärke, Fenstern eine Laibung, Pfosten einen Fuß und Lasten ein Auflager. Setze Beschläge an Verbindungen, Abrieb an Laufkanten, feuchte Steine an die Wasserlinie. Verwende dieselben Holzarten, Profile und Symbole im Viertel. Variiere Dachhöhen, Anbauten und Abstände nach Funktion. In mehrsprachigen Gebieten kennzeichnen Symbole die Läden.
- **Gezielt verteilen.** Platziere Eingang, Treppe, markante Bäume und Blickfang mit `place`. Verwende `scatter` mit `spacing`, `scale` und `exclude` für Gruppen. Lass zwischen ihnen ruhige Flächen. Berücksichtige Kronenradius und Kameraschwenk, denn der Anker kann außerhalb einer Sperrfläche liegen, während die Krone hineinragt. Bei `ground` addiert `snap` nur die Bodenhöhe am Anker. Prüfe breite Fundamente gesondert.
- **Wiederholungen günstig halten.** Baue einen Prototyp je Variante. Die Mühle verwendete neun Pflanzenprototypen für 4.330 Platzierungen in 173 Gruppen mit 18 m breiten Zellen. Wähle `chunk` passend zu Sichtweite und Bebauung. Halte die Geometrie, die eine Silhouette oder Öffnung bestimmt, auch aus der Ferne lesbar.

### Von der geraden Stütze zur Wurzel

Erzeuge organische Träger mit `sweep` aus Punkten `[x,y,z,Radius]`. Verwende für wechselnde Querschnitte ein `loft` aus Ringen mit gleicher Punktzahl und Umlaufrichtung. Halte den ersten Punkt jedes Rings auf derselben Seite. Prüfe bei engen Bögen Selbstüberschneidungen. `theo spec sweep loft` zeigt die Syntax.

**`stuetze.json`**

```json
{"v":1,"parts":[
  {"id":"Wurzel","shape":{"sweep":{"segments":16,"steps":4,"fluting":0.12,"twist":28,"limit_bends":true,
    "path":[[-1.4,0,0.12,0.18],[-0.86,0.09,0.39,0.24],[-0.24,0.02,1.06,0.205],[-0.03,0,1.31,0.16],[0,0,1.47,0.15]]}}},
  {"id":"Seitenast","shape":{"sweep":{"segments":10,"steps":3,"limit_bends":true,
    "path":[[-0.56,0,0.72,0.115],[-0.31,-0.16,0.89,0.088],[0.12,-0.11,1.14,0.073],[0.28,-0.06,1.53,0.068]]}}},
  {"id":"Auflager","shape":{"loft":{"caps":"fan","rings":[
    [[-0.21,-0.18,1.4],[0.21,-0.18,1.4],[0.21,0.18,1.4],[-0.21,0.18,1.4]],
    [[-0.46,-0.24,1.62],[0.46,-0.24,1.62],[0.46,0.24,1.62],[-0.46,0.24,1.62]]
  ]}}}
]}
```

```sh
theo -f stuetze.json -m b
theo -f stuetze.json -m t -o stuetze.glb
theo -f stuetze.json -v front:beauty:256:4 -o stuetze.png
```

Die Wurzel greift knapp 5 cm in den Boden. Die Oberkante des Auflagers ist mit 1,62 m zugleich das Maximum der Begrenzungsbox. Ragt ein Ast darüber, korrigiere den letzten Querschnitt und seine Richtung. Prüfe das Profil auch von der Seite. Das Beispiel hat 748 Dreiecke.

Teile große Orte in benannte Baugruppen auf. Bei der Mühle erzeugte ein Python-Skript aus gemeinsamen Maßen 137 Theo-Aufträge mit insgesamt 19.331 Bauteilen für den Hauptbau. Der Export fasste statische Flächen mit gleichem Material pro Gruppe zusammen. Behalte getrennte Drehpunkte und lokale UVs bei. Speichere Zwischenergebnisse nach dem Inhalt von Theo-Binärdatei, Modell und Materialprofil.

## 4. Ausführbare Probe mit Bach und Steg

Speichere die nächsten beiden Blöcke unter den angegebenen Namen in einem leeren Arbeitsordner. Die Probe erklärt Anschlüsse, Verteilung und Export. Für ein fertiges Gebiet forme den geraden Uferverlauf aus der Geländekontur und ersetze die einfachen Testformen durch die passenden Ortsmodule.

**`gebiet.world.json`**

```json
{
  "v":1,"seed":89,"chunk":8,"view":[3.2,-4.95,2.23],"far":60,
  "prototypes":[
    {"id":"deck","program":"b2.4 .24 .14@z.44@y-1.43!12@y.26","colliders":1,
     "look":{"materials":[{"color":"b27a47","detail":{"pattern":"root","axis":[1,0,0],"scale":6,"bump":0.19}}]}},
    {"id":"steg","program":"traeger:b.18 3.36 .22@x.89@z.26~x;pfosten:c.083 1.23 10@x1.09@z1.045@y-1.43!3@y1.43~x;handlauf:b.125 3.16 .1@x1.09@z1.52~x;kappe:c.09 .052 10@x1.09@z1.686@y-1.43!3@y1.43~x",
     "look":{"materials":[{"color":"66391e","roughness":0.56,"detail":{"pattern":"root","axis":[1,0,0],"scale":5,"bump":0.15}}]}},
    {"id":"ufer","program":"b64 24 .51@z.255","colliders":1,
     "look":{"materials":[{"color":"6e7534","detail":{"pattern":"moss","scale":3,"bump":0.3,"grain":0.52}}]}},
    {"id":"bett","program":"b64 3.1 .2@z-.1","look":{"materials":[{"color":"625849","detail":{"pattern":"stone","scale":3}}]}},
    {"id":"bach","program":"b64 3.1 .18@z.09","look":{"materials":[{
      "color":"568e96","roughness":0.128,"transmission":{"amount":0.806,"ior":1.333,"distance":0.35,"attenuation":"448082","scatter":"729eac"},
      "detail":{"pattern":"current","scale":2.24,"bump":0.168,"flow":{"velocity":[1.1,0,0],"streaks":0.78,"foam":0.29,"color":"edf9fc"}}}]}},
    {"id":"kiesel","program":"i1 1*.69 .48 .41r7 14 12;i1 0*.42 .32 .29@.43 .33 .06",
     "look":{"materials":[{"color":"676254","detail":{"pattern":"stone","scale":5,"bump":0.21,"variation":0.29}}]}},
    {"id":"binsen","program":"k.039 .72 0 5@z.36ry31!7;k.03 .58 0 5@z.29ry11!4",
     "look":{"materials":[{"color":"afb64c","detail":{"pattern":"foliage","scale":2}}]}},
    {"id":"kiefer","recipe":{"v":1,"seed":24681,"make":{"pine":{"height":5.8,"tiers":6}}},"lod":[800,480],"distances":[10,20]}
  ],
  "place":[{"id":"deck","at":[0,0,0]},{"id":"steg","at":[0,0,0]},{"id":"bett","at":[0,0,0]},{"id":"bach","at":[0,0,0]},
           {"id":"ufer","at":[0,13.55,0]},{"id":"ufer","at":[0,-13.55,0]}],
  "scatter":[
    {"id":"kiesel","rect":[-9,1.31,9,1.72],"count":21,"z":0.26,"scale":[0.8,1.34],"spacing":0.43,"exclude":[[-1.85,1,1.85,2]]},
    {"id":"kiesel","rect":[-8,-1.64,8,-1.32],"exclude":[[-1.85,-2,1.85,-1]],"count":25,"z":0.28,"scale":[0.8,1.26]},
    {"id":"binsen","rect":[1.85,1.58,6.7,2.4],"count":28,"z":0.5,"scale":[0.52,1.14]},
    {"id":"binsen","rect":[-6,-2.36,-1.55,-1.58],"count":18,"z":0.5,"scale":[0.41,1.2]},
    {"id":"binsen","rect":[1.52,-2.14,5,-1.55],"count":34,"z":0.5,"scale":[0.3,1.05]},
    {"id":"kiefer","rect":[-22,3,22,22],"count":121,"z":0.49,"scale":[0.42,1.38],"spacing":1.74,"exclude":[[-2.2,2,2.2,14]]}]
}
```

**`licht.json`**

```json
{
  "size":[640,360],"samples":12,"denoise":true,"background":"d4dfcb","sampling":"stratified","bounces":3,"contrast":1.14,"time":0.25,"seed":7,
  "camera":{"target":[0,0.65,0.85],"fov":47},"environment":0.67,
  "sky":{"zenith":"a2cde3","horizon":"bfd5c4","ground":"472023"},
  "atmosphere":{"density":0.014,"steps":6,"distance":53},
  "lights":[{"from":[-0.8,0.51,0.71],"power":5.53,"color":"ffdfac","angle":7,"volume":0.07},
            {"from":[0.76,-0.28,0.61],"power":1.99,"color":"a0e3ff","angle":9,"volume":0.08}]
}
```

```sh
theo world gebiet.world.json --preview --device cpu --look licht.json --godot -o probe-01 --stats
```

Bei unverändertem Beispiel sind in Theo 1.4.0 acht Prototypen und 253 Instanzen zu erwarten. Das Deck endet bei Y = ±1,55 m. Dort beginnen die Ufer. Beide Oberkanten liegen bei 0,51 m. Die zwölf Bohlen teilen sich eine flache Kollisionsbox. Das Geländer ist separat und hat in der Probe keine Kollision. Für den Spieleinsatz bei Bedarf schmale seitliche Kollisionen ergänzen und den Durchgang erneut prüfen.

Öffne `probe-01/world.png` und `probe-01/view.png` nebeneinander. Das zweite Bild zeigt die Auswahl nach Entfernung aus derselben Kamera. Prüfe Wasserlinie, Schattenkontakt, freien Zugang und Unterschiede der Baumkronen. Für eine zweite Aufnahme ändere in einer Kopie von `licht.json` nur `time` von 0.25 auf 1.5 und verwende einen frischen Zielordner.

## 5. Materialkarten wie bei der Mühle erzeugen

Binde die Lichtstimmung erst beim Beleuchten der Szene ein. Für wiederverwendbare Oberflächen rendere getrennt Grundfarbe (`albedo`) und Normalen (`normal`). Diese Probe bildet vier Meter auf 640 Pixel ab. Der größere Musterkörper hält seine Kanten außerhalb des Bildes.

**`muster.json`**

```json
{"v":1,"parts":[{"id":"Muster","shape":{"box":[5,5,0.23]}}]}
```

**`strom.look.json`**

```json
{
  "size":[640,640],"samples":4,"time":2.57,"seed":3886,"threads":12,
  "camera":{"eye":[0,0,6],"target":[0,0,0],"height":4,"up":[0,1,0]},
  "materials":[{"color":"163545","roughness":0.35,"detail":{
    "pattern":"current","scale":2.24,"seed":89723,"contrast":0.79,"bump":0.26,"grain":0,"variation":0.13,
    "flow":{"velocity":[0.01,-1.7,0],"streaks":0.68,"foam":0.595,"color":"edf9fc"}
  }}]
}
```

```sh
theo -f muster.json --look strom.look.json --device cpu --pass albedo -o Strom.png
theo -f muster.json --look strom.look.json --device cpu --pass normal -o Strom_N.png
```

Für die sieben Mühlenmuster entstanden zwölf Karten. Übernimm die Zahlen als Ausgangswerte und prüfe die Größe an einer bekannten Kante im Spiel. Die Spalten entsprechen den JSON-Feldern.

| Einsatz | pattern | color | scale | bump | contrast | detail.seed | Ausgabe |
|---|---|---|---:|---:|---:|---:|---|
| Strömung | current | 163545 | 2.24 | 0.26 | 0.79 | 89723 | Farbe + Normalen |
| Kleine Wellen | current | 142935 | 1.53 | 0.205 | 0.52 | 89724 | Normalen |
| Borke | root | 916b49 | 1.83 | 0.409 | 0.93 | 89725 | Farbe + Normalen |
| Moospolster | moss | 7a913d | 1.61 | 0.39 | 0.87 | 89726 | Farbe + Normalen |
| Blattadern | foliage | 9bb053 | 1.18 | 0.27 | 0.87 | 89727 | Farbe |
| Leinen | fabric | dfcca1 | 0.326 | 0.379 | 0.727 | 89728 | Farbe + Normalen |
| Patina | oxide | 87c7b1 | 0.911 | 0.468 | 0.957 | 89729 | Farbe + Normalen |

- Setze bei kleinen Wellen in `detail.flow` die Werte `streaks` auf 0.14 und `foam` auf 0.085. Entferne bei den fünf Mustern ab Borke `flow`, setze `grain` auf 0.52 und verwende für `detail.tint` in Tabellenreihenfolge `382a25`, `32401d`, `2b4825`, `8f6e45` und `86512b`.
- Richte Borke senkrecht aus. Verwende `box:[5,0.23,5]`, `eye:[0,-6,0]` und `up:[0,0,1]`. Richte die Fasern im Spiel entlang der Bauteile aus. Prüfe Kachelübergänge unter flachem Licht und bei Bewegung. Verwende in Godot `source_color` für Farbe und `hint_normal` für Normalenkarten. Prüfe die Richtung der Reliefs am Zielmaterial.
- Mische Moos bevorzugt auf feuchten, nach oben offenen Flächen ein. Trenne Farbvariation, Oberflächenrelief und Rauheit. Glanz auf nassem Holz und eine trockene, matte Oberkante machen den Wasserstand ablesbar.

## 6. Wasser und Licht in zwei Schritten abstimmen

### Strömung und Licht in der Theo-Vorschau

Forme Bett, Wasserkörper und Ufer getrennt. Gib dem Wasser für `transmission` ein geschlossenes Volumen. Orientiere `detail.flow.velocity` in Metern pro Sekunde entlang der tatsächlichen Strömung. Forme einen Fall aus mehreren unterschiedlich breiten, sich verjüngenden Bändern mit Lücken. Setze Tropfen und Gischt dort, wo Wasser abreißt oder auftrifft. Die Färbung ergibt sich auch aus der Weglänge durch das Wasser.

Das Sonnenrad verwendete für den Überlauf `roughness=0.128`, `ior=1.333`, `amount=0.806`, `distance=0.124`, `velocity=[-0.16,-0.84,-2.16]`, `streaks=0.718` und `foam=0.512`. Ein ruhiges Becken braucht eine schwächere, waagerechte Strömung.

Nutze eine warme Hauptquelle und kühles Gegenlicht. Prüfe die Schatten zuerst ohne Nebel. Die Werkstattansicht begann bei 672 × 504 mit zwei Samples. Für die Schlussansicht nutzten wir 1600 × 1200, 18 Samples, `sampling="stratified"`, `bounces=3` und `denoise=true`.

### Bewegung und Licht in der Spielengine

`time` verändert die Theo-Vorschau. Bewegung im Spiel benötigt eine eigene Zeitsteuerung und passende Shader. Übertrage den Ablauf der Mühle auf den jeweiligen Ort.

1. Führe die Wasserbänder über Querschnitte mit linker und rechter Kante und einer Dicke. Speichere die Breite als U von 0 bis 1. Die Mühle kodiert die normierte Laufzeit und die Bewegungszone in `UV.y = 2 * zone + v`. Dies ist eine eigene Vereinbarung zwischen Export und Shader. Ordne im Shader jeder Zone ihre Laufzeit zu.
2. Lass gefüllte Schaufeln mit dem Rad drehen. Löse Wasser an der Lippe nach dem Drehwinkel und führe es danach in Fallrichtung weiter. Überlagere Strömung und kleine Wellen mit versetzten Phasen. Begrenze Schaum auf Kontaktstellen. Prüfe bei Brechung die Tiefe, damit sich Vordergrundobjekte nicht ins Wasser ziehen.
3. Reagiere auf einen Schieber mit einer zeitversetzten Durchflusskurve für Rad, Fall, Gischt und Ton. Bei der Mühle speicherten wir 36 Werte im Abstand von 0,125 s. Die erste Schaufel reagierte nach rund 0,96 s, die große Gischt nach 2,84 s, das Ende des Falls nach 4,12 s. Leite diese Zeiten bei einem neuen Ort aus Weg und Geschwindigkeit ab.
4. Übertrage die Lichtidee in die Zielengine und prüfe sie mit der Spielkamera. Setze Nebel nach Tiefe und Höhe ein, warme Akzente an bewohnten Stellen und Glanz nur an ausgewählten Kanten. Prüfe bei Nacht, ob der Spieler Stufen und Ausgänge noch erkennt. Reduziere zuerst überstrahlende Quellen, bevor du die ganze Szene abdunkelst.

## 7. Prüfen, korrigieren und übergeben

| Befund | Nächster Schritt |
|---|---|
| Alles wirkt wie ein Raster | Betrachte die Silhouette ohne Streudekoration. Versetze Nebengebäude, setze ungleiche Gruppen und lass Raum zwischen ihnen. Bewahre gemeinsame Anschlüsse. |
| Pfosten schweben, Stufen schneiden ein | Miss die tatsächliche exportierte Oberfläche an beiden Enden und allen Ecken. Korrigiere Ursprung, Auflager und Höhen im Generator. |
| Ufer wirkt wie ein blauer Strich | Prüfe Querschnitt, Tiefe, Fließrichtung und Kontaktkante getrennt. Vergleiche zwei Zeitpunkte mit identischer Kamera. |
| Bäume springen oder verdecken den Weg | Vergleiche die zwei Vorschauen und fahre im Spiel über die Umschaltdistanzen. Passe Zellgröße, Ausschlussflächen und Detailstufen an. |
| Optik stimmt, Spieler bleibt hängen | Zeige Kollisionen an. Teile grobe Boxen um Öffnungen auf. Prüfe die echte Spielerbreite, Kopffreiheit und die Kamera beim Rückwärtsgehen. |

- Prüfe Exitcode und `world.json` mit `ok`, `bounds` und `prototypes`. Bei Exit 4 ist ein Qualitätsziel verfehlt. Untersuche das betroffene Modell. `--max-tris` prüft ein Budget. Zum Vereinfachen verwende sinkende `lod`-Grenzen mit steigenden `distances`. Vergleiche `full.triangles`, `full.resources.stored_triangles` und `view.triangles`. Miss die Bildzeit gesondert im Spiel.
- Für den Standardimport in Godot kopiere `world.tscn`, `world.gd` und `library.glb` zusammen. Warte den Import ab und instanziiere die Szene. Der Export enthält die Achsenumrechnung bereits. Bei einem eigenen Import der Rohdaten aus `placements.bin` gilt für Positionen einmalig `(x,y,z) → (x,z,-y)`. Kontrolliere auch Drehung, Größen und Materialzuweisung.
- Teste bei einem Spielauftrag Hin- und Rückweg mit Figur und Kamera, enge Stellen, Geländekanten, Übergänge und Nebenwege. In frei erkundbaren Gebieten bleiben auch Rasen und Nebenflächen begehbar. Verwende den vorgesehenen Engine-Build, beim Mühlengebiet zuerst den Godot-24-Fork. Prüfe bewegte Effekte auch beim Anhalten, Wiederanlaufen und bei unterschiedlichen Bildraten.
- Liefere die editierbaren Quellen, Version, Seeds, Bauaufruf und vergleichbare Bilder. Nenne die gezielt behobenen Abweichungen sowie offene Prüfungen. Weise Theo-Vorschau, Engine-Import und tatsächlich gespielte Route getrennt aus. Fehlt der Zugriff auf die Zielengine, beschreibe präzise, was du bis zum Export verifiziert hast.
