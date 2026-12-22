# Theo3D optimal nutzen

Für jeden KI-Agenten, der Befehle ausführen kann, etwa Claude, Codex, Cursor oder Gemini.

Du schreibst ein kurzes Rezept, Theo3D baut daraus ein geprüftes 3D-Modell, ein Bild oder eine Szene. Das Bauen dauert meist nur Sekundenbruchteile. Teuer sind die Tokens, die du liest und schreibst.

## Die wichtigsten Regeln

1. **Nimm den kürzesten Weg.** Einzelnes Objekt: Kurzform. Szene: TheoScript mit fertigen Vorlagen. Kein JSON von Hand.
2. **Lade nur die Hilfe, die dir fehlt**, zum Beispiel `theo spec csg bevel`. Nie `theo spec` ohne Thema.
3. **Erst prüfen, dann speichern.** Ohne `-o` wird nur geprüft.
4. **Ändere nur die fehlerhafte Stelle.** Schick nicht das ganze Rezept neu.
5. **Sieh dir das Ergebnis an.** `"ok":true` heißt nur, dass die Geometrie gültig ist, nicht dass sie gut aussieht.
6. **Hol keine großen Dateien in den Chat**, also kein `--unpack`, `--expand`, `world.json`, `review.json` oder GLB.
7. **Heb das kurze Rezept auf.** Es ist die Quelle für jede spätere Änderung.

## Start

`theo --version` zeigt, ob das Programm da ist. Meldet ein Szenen-Rezept bei der Zeile `unit cm` einen Fehler, ist die Version älter. Dann schreib TheoScript in Metern mit allen drei Koordinaten und definiere Vorlagen vorher (`prefab Lampe lamp`, dann `put Lampe 2,1,0`). In der Kurzform fehlt dann der Kreis `!12^`.

## Welcher Weg für welche Aufgabe?

| Aufgabe | Weg | Hilfe dazu |
| --- | --- | --- |
| Einzelnes Objekt | Kurzform: `theo 'cm;b10 10 2'` | unten, sonst `theo spec b c ops` |
| Mehrere Bohrungen, Maße mit Namen | v3: `theo 'v3;w=12mm;b(w)'` | `theo spec v3 fn` |
| Genaue Zielmaße treffen | `theo agent JOB.json` | `theo spec agent goals budget` |
| Landschaft, Raum, Szene | TheoScript: `theo script DATEI.ths` | unten, sonst `theo spec script areas` |
| Wasser, Wurzeln, Licht durch Öffnungen | TheoScript | `theo spec nature` |
| Spielobjekt mit Detailstufen | `theo game` | `theo spec game atlas` |
| Material, Kamera, Bild | `-p`, `-v`, `--look` | `theo spec image camera paint` |

Nicht möglich: Animationen, Skelette, Physik, Blender-Dateien bearbeiten. Sag das gleich.

## Einzelne Objekte: die Kurzform

Ein Stuhl in 44 Tokens:

```sh
theo 'cm;seat:b40 40 4@z45;legs:c2 45@17 17 22.5~xy;back:b40 3 45@0 18.5 68' -m b
```

| Schreibweise | Bedeutung |
| --- | --- |
| `cm;` oder `mm;` am Anfang | Einheit der Eingabe, sonst Meter. **Messwerte kommen immer in Metern zurück.** |
| `b X Y Z` · `c R H` · `k R H` · `s R` · `p R r H` · `t R r` | Quader, Zylinder, Kegel, Kugel, Rohr, Ring. R ist der Radius. |
| `@5 0 2` · `@z5` · `rx90` · `*2` | verschieben, drehen, vergrößern, der Reihe nach von links |
| `~x` · `~xy` | spiegeln: aus einem Teil werden zwei oder vier |
| `!4@x30` · `@x50!6` | vier Stück in einer Reihe · sechs im Kreis um Z |
| `!12^ry30@z500` | zwölf im Kreis um Y, die aufrecht bleiben |
| `name:c2 5` | Teil benennen, für Farbe und Messung |
| `rad=t30 4;$rad;$rad@x80` | einmal beschreiben, mehrfach verwenden |
| `A;B;-` · `;+` · `;&` | B aus A ausschneiden, vereinen, Schnittmenge. Genau zwei Teile. |

Jede Form liegt mit der Mitte im Nullpunkt, Z zeigt nach oben. Damit ein 45 cm hohes Bein auf dem Boden steht, braucht es `@z22.5`.

Prüfen, ansehen, speichern:

```sh
theo 'cm;b10 10 2;c3 5;-' -m kind
theo 'cm;top:b120 70 4@z73;leg:b6 6 71@55 30 35.5~xy' -p top=walnut -p steel -v iso:beauty:384:8 -o tisch.png
theo 'cm;top:b120 70 4@z73;leg:b6 6 71@55 30 35.5~xy' -p top=walnut -p steel -o tisch.glb
theo 'v3;w=12mm;b(w,w/2,1mm)-row(c(.5mm,3mm,8)@x(-4.5mm),4,x(3mm))' -o platte.stl
```

- `-m b` liefert die Außenmaße, `-m t` die Dreiecke, `-m kind` das Ergebnis eines Schnitts. Das reicht fast immer.
- Farben: `brass`, `copper`, `steel`, `slate`, `porcelain`, `walnut` oder `RRGGBB`. Formate: `.glb .gltf .obj .stl .png`.

## Szenen: TheoScript

Ein Rastplatz in 124 Tokens. Als UTF-8 in `rast.ths` speichern:

```text
world Rastplatz seed=7
unit cm
biome heath summer
model Bank at=0,0
  box Bark 0,0,45 180,40,6
  box Bark 0,18,68 180,4,44
  box Iron -70,0,21 6,36,42 repeat=2 by=140,0
end
row lamp 2 -200,60 400,0
put rock 260,-60
camera 350,-650,260 0,0,110 fov=40
lighting golden_morning
```

```sh
theo script rast.ths --check --draft
theo script rast.ths -o rast01 --review --focus Bank --device auto
theo script rast.ths -o rast-fertig --preview --device auto
```

**Grundregeln**

- Ein Befehl pro Zeile, `world NAME` zuerst. Listen mit Komma und ohne Leerzeichen, Dezimalpunkt, `#` für Kommentare.
- `unit cm` lohnt sich bei vielen eigenen Maßen. Es gilt auch für `scale` bei `landmark` und für `width` bei `river`. Besteht die Szene nur aus Vorlagen, bleib bei Metern.
- `model NAME` legt ein Modell nur fest, `put NAME x,y` stellt es hin. `model NAME at=0,0` macht beides. Nimm nie beides zusammen, sonst steht ein Stück zu viel da.
- Fertige Materialien: Stone, Bronze, Copper, Gold, Bark, Moss, Leaf, Iron, Water, Foam, Linen. Eigene: `mat Rot b03020 rough=.6`.
- Setz eine eigene `camera` und einen festen `seed`. Dann bleibt das Bild bei Änderungen vergleichbar.

**Formen im `model`**: `MITTE` sind immer drei Zahlen `x,y,z`.

| Zeile | Form |
| --- | --- |
| `box MAT MITTE BREITE,TIEFE,HÖHE` | Quader |
| `cylinder MAT MITTE R H` · `cone MAT MITTE R H` | Zylinder, Kegel |
| `orb MAT MITTE RX,RY,RZ` · `hoop MAT MITTE R r` | Kugel oder Ei, Ring |
| `lathe MAT MITTE r,z r,z r,z …` | runder Körper aus seinem Querschnitt: Schale, Brunnen, Säule |
| `beam MAT START ENDE BREITE DICKE` | Balken zwischen zwei Punkten |
| `tube MAT x,y,z,r x,y,z,r …` | Rohr oder Seil, darf sich nicht selbst berühren |

Zusätze am Zeilenende:

- `angle=X,Y,Z` dreht ein Teil in Grad **an Ort und Stelle**, bei `box`, `cylinder` und `cone`. `angle=30,0,0` hebt die hintere Kante (+Y), `angle=0,30,0` senkt die rechte (+X). `rot=` dreht dagegen um den Nullpunkt des Modells und verschiebt das Teil dabei.
- `repeat=4 by=50,0` wiederholt in einer Reihe.
- `repeat=14 spin=25.714` wiederholt im Kreis um Z, jedes Stück dreht sich mit. `spin` ist 360 geteilt durch die Anzahl, der Radius ergibt sich aus der Mitte. Gut für Mauerringe und Pflaster.

Ein Brunnen mit Wasser und Satteldach braucht so nur sechs Zeilen:

```text
model Brunnen at=0,0
  lathe Stone 0,0,0 85,0 115,0 115,70 122,70 122,82 82,82 82,70 85,70
  cylinder Water 0,0,45 86 6
  box Bark -105,0,135 14,14,270 repeat=2 by=210,0
  cylinder Bark 0,0,190 7 230 angle=0,90,0
  box Bark 0,-55,262 290,140,7 angle=30,0,0
  box Bark 0,55,262 290,140,7 angle=-30,0,0
end
```

**Ganze Umgebungen**, jede Zeile höchstens einmal:

- `biome ancient_forest|alpine|heath summer|autumn|winter` bringt Boden, Felsen, Bäume und Pflanzen mit. In der Mitte ist der Boden eben auf Höhe 0.
- `settlement gothic_ruins|village` stellt einen gepflasterten Weg, eine Häuser- oder Ruinenzeile, Laternen und ein Tor auf. Für einen eigenen Platz weglassen.
- `river mountain|stream`
- `decorate moss roots leaves debris`
- `lighting golden_morning|overcast|blue_hour`

Dazu `landmark fallen_bell|gate|spire|oak`, mehrfach mit eigenem `id=`. Was hier fehlt, baust du selbst als `model`.

**Große Räume** in einer Zeile, frei begehbar in genau der genannten Größe `Breite,Tiefe,Höhe`:

```text
world Burg seed=1907
hall 14,34,10 style=castle
lighting golden_morning shaft=false
```

- `hall B,T,H style=stone|castle|temple|industrial|timber|elven|dwarven|desert|station|nordic|underworld`. Ein Wort ändert Wände, Säulen, Fenster und Decke zusammen. Dazu passen `columns=8` je Reihe, `windows=tall|high|none`, `arch=round|pointed|flat`, `roof=beams|vault|flat|pitched|open`, `doors=0..2` und `lamps=0..4`.
- `cave B,T,H` für Höhlen, `canyon B,T,H` für Schluchten, beide mit `style=rock|ice|lava|moss|sandstone|limestone|dune|crystal|abyss`.
- `landscape B,T edge=mountains|hills|open` für offenes Land. Nimm es statt `biome`.
- Der Eingang liegt bei −Y, der Boden auf Höhe 0. Mehrere Räume brauchen je ein eigenes `id=` und `at=`.

Bau solche Räume nicht von Hand nach, eigene Möbel und Figuren stellst du einfach hinein. Alle Werte zeigt `theo spec areas`. Geht nur, wenn `theo info --check` den Eintrag `spaces` zeigt.

**Aufstellen**

- `put ID x,y` ein Stück, `row ID N START SCHRITT` eine Reihe
- `trail ID N PUNKT PUNKT …` entlang eines Weges
- `scatter ID N x0,y0,x1,y1 spacing=1` zufällig verteilt
- `grid ID 4,3 START SCHRITTX,SCHRITTY` in Reihen und Spalten, `ring ID N MITTE RADIUS` im Kreis
- `put Krug on=Tisch` oder `put Kiste right=Tisch gap=.1` stellt etwas an ein anderes Stück, ohne dass du rechnest. Es gibt `right`, `left`, `front`, `behind`, `on` und `under`, mit `shift=x,y` verschiebst du nach. Das andere Stück muss vorher stehen. `Tisch:2` meint das zweite.
- `repeat 3 by=3.2,0` bis `end` wiederholt eine ganze Gruppe, etwa einen Tisch mit Hockern und Krug

Dazu passen `yaw=GRAD` und `scale=FAKTOR`. Positives `yaw` dreht von oben gesehen gegen den Uhrzeigersinn. Die Tür von `house` zeigt ohne `yaw` nach −Y, mit `yaw=90` nach +X.

**Größe der Vorlagen** in Metern (Breite × Tiefe × Höhe): lamp 0,6×0,6×3,1 · rock 1,2×1,4×0,8 · river_rock 3,1×2,5×1,2 · pine 2,9×3,1×6 · fir 5,7×6×12 · oak 9,8×9,3×12 · house 4,8×5,1×5,8 · bridge 6,8×3×2,7 · gate 10,2×1,9×12 · spire 5,4×5,4×17 · fallen_bell 12×13×13. An einer Ecke statt mittig beginnen lodge 5,8×5,1×5,7 · cloister 5,9×5,2×10 · paving 5,4×3, flach.

### Eigene Sammlung: einmal bauen, immer wieder verwenden

Gelungene Modelle kommen in eine Sammlung, eine einfache Textdatei mit der Endung `.thlib`. In der nächsten Szene reicht dann eine Zeile. Leg für jede Welt und jeden Stil eine eigene Sammlung an, damit sich die Stile nicht mischen.

```sh
theo library save markt.ths --only Fass,Fischstand -o winter01.thlib
theo library list winter01.thlib --find fass --details
theo script neu.ths --library winter=winter01.thlib -o neu01 --review --brief --device auto
```

In `neu.ths` steht dann:

```text
use winter:Fass as=Rotfass color.Bark=7a2f22
row Rotfass 4 200,0 90,0
```

- Such zuerst in der Sammlung und bau nur, was fehlt. Hol die Sammlung selbst nicht in den Chat, `list` reicht.
- `color.NAME=RRGGBB` ändert eine Farbe, `p.NAME=ZAHL` einen freigegebenen Wert. Den legst du im Modell mit `param hoehe 200` vor der ersten Form fest und benutzt ihn als `$hoehe`.
- Größen stimmen immer, auch wenn eine Szene in Metern und die andere in Zentimetern geschrieben ist. Nur `p.`-Werte gelten in der Einheit des gespeicherten Modells, `--details` zeigt sie an.
- `--base winter01.thlib` erweitert die Sammlung. Geschrieben wird immer eine neue Datei, etwa `winter02.thlib`.
- `library split SZENE.ths -o ORDNER` trennt eine fertige Szene in Sammlung und kurze Szene.

Geht nur, wenn `theo info --check` den Eintrag `library` mit `true` zeigt.

### Figuren aus Anima

```text
unit cm
actor Magier at=100,300 clip=Gang
walk Magier to=100,-200 seconds=5
```

Aufruf mit `--actor Magier=Magier.glb --anima-runtime PFAD/anima.mjs -o Ordner`. Die Figur steckt danach in `world.glb`, aber nicht in den Vorschaubildern. Ohne `walk` steht sie. Der Weg ist gerade und muss frei sein, normal sind 1 bis 1,3 m pro Sekunde. Geht nur, wenn `theo info --check` den Eintrag `actor_moves` zeigt.

**Für Godot:** denselben Aufruf mit `--godot-only` ergänzen, `-o` darf direkt in das Godot-Projekt zeigen. Es entstehen fünf Dateien, die zusammenbleiben müssen. `world.tscn` in die eigene Szene ziehen, fertig: Die Figur läuft beim Start von selbst. Danach übernimmt das Spiel mit `$TheoWorld/Actors.figure("Magier")` und `$TheoWorld/Actors.player.play("walk")`. Braucht `actor_godot` in `theo info --check`. Es ist kein Zusatzprogramm und kein bestimmtes Godot nötig, ein eigener Umbau von Godot 4 geht genauso.

## Schwierige Dinge: fertige Rezepte

Für manches gibt es keinen eigenen Befehl. Dafür stehen geprüfte Rezepte in [docs/techniques.md](docs/techniques.md) (englisch). Öffne die Datei, **bevor** du so etwas selbst ausprobierst, und lies nur den passenden Abschnitt:

| Du brauchst | Abschnitt |
| --- | --- |
| Sonnensegel oder Markise, die zwischen Pfosten durchhängt | Sails and awnings |
| Banner, Vorhang, Decke über einer Kante, Wimpelkette | Cloth |
| Seil, Kette oder Netz mit Durchhang, Knoten, aufgerolltes Seil | Ropes, chains and nets |
| Schnee auf Dach und Ast, Verwehung, Trampelpfad, Eiszapfen | Snow |
| Strohdach, Fell | Fur and thatch |
| Berge und Ferne mit Dunst | Mountains and far background |
| Kamera, Abstände und Lichtrichtung aus einem Konzeptbild | Reading a concept picture |

Jeder Abschnitt hat eine vollständige Szene, die sofort läuft, dazu Bild, wichtige Zahlen, typische Fehler und die Zahl der Dreiecke. Dieselben Szenen liegen in `examples/script/techniques/`. Übernimm die Zeilen und ändere die Zahlen.

## Arbeitsablauf

1. **Planen.** Leg Maßstab, Blickrichtung und die drei auffälligsten Formen fest.
2. **Grob bauen.** Große Formen zuerst, dann `--check --draft`.
3. **Ansehen.** `--review` liefert `world.png` und `angle.png`. Öffne beide. `--focus NAME` richtet das zweite Bild auf dieses Modell, `--device auto` nutzt die Grafikkarte, wenn es geht.
4. **Verbessern.** Höchstens die drei auffälligsten Fehler auf einmal, dann neu ansehen.
5. **Abgeben.** Ohne `--draft` neu bauen. Übergib Rezept, Bild und Modell.

**Hinweise lesen.** Jede Antwort auf ein Rezept, auch bei `--check`, nennt kleine Baufehler unter `hints`. Dafür braucht es kein Bild:

| `why` | Bedeutung | Was tun? |
| --- | --- | --- |
| `gap` | Das Teil in Zeile `line` schwebt oder verfehlt `near` knapp. | Um `gap` verschieben oder verlängern. Die Werte stehen in der Einheit des Modells. |
| `unattached` | Der Efeu hängt nicht an der Wand. `free` ist der lose Anteil, `1` heißt ganz lose. | Die Punkte um `gap` zur Wand rücken. |
| `through` | Eine Wurzel, ein Ast oder Efeu ragt quer durch `near`. `at` ist die Mitte des verdeckten Stücks. | Punkte um den Stein führen, bei Wurzeln auch `around=auto`. |

Fehlt `near`, gehört das nächste Teil zu einem anderen Modell. Gewollt Schwebendes mit viel Abstand meldet Theo nicht. Ist ein Hinweis gewollt, lass ihn stehen: Der Export ändert sich dadurch nie. Braucht `hints` unter `script_features` in `theo info --check`.

Achte im Bild auf falsche Größenverhältnisse, überstrahlte Stellen und Lücken, die der Hinweis nicht kennt. Lass Teile leicht ineinanderstecken, statt sie genau aneinanderzulegen.

Die Antwort auf `--review` nennt Auffälliges unter `issues`: `coarse_focus` und `coarse_prominent_model` (Hauptmotiv oder ein großes Teil im Bild ist sehr einfach gebaut), `focus_hidden_or_small` (verdeckt oder zu klein), `implicit_camera` (`camera`-Zeile fehlt), `draft_maps_skipped` (Entwurf, am Ende ohne `--draft` bauen), `model_hints` (es gibt `hints`, siehe oben). Das sind Vorschläge, keine Fehler. Entscheide nach dem Bild.

## Tokens sparen

| Teuer | Sparsam (gezählt mit o200k_base) |
| --- | --- |
| ganze Hilfe, 5.210 Tokens | `theo spec b c ops`, 167 Tokens |
| Tisch als JSON, 210 | Tisch in Kurzform, 26 |
| Maße von fünf Teilen mit `-s`, 405 | `-m b`, 31 |
| `review.json` lesen, etwa 3.000 | `--review --brief`, unter 110 |
| `0.65` schreiben, 3 | `65` in Zentimetern, 1 |

Mehrere Prüfungen in einem Aufruf: Bei `theo -i` ist jede Zeile eine Anfrage, `^alt=>neu` ändert eine Stelle, `?b` misst:

```sh
printf 'cm;top:b120 70 4@z73;leg:b6 6 71@55 30 35.5~xy\n^z73=>z75\n?b\n' | theo -i
```

Mach kleine Bilder zum Prüfen und nur das letzte groß.

## Wenn etwas nicht klappt

| Meldung | Ursache und Lösung |
| --- | --- |
| `"err":"syntax","at":9` | Fehler an Zeichen 9, gezählt ab 0. `need` sagt, was dort fehlt. |
| `"err":"operands","need":2` | Ein Schnitt braucht genau zwei Teile. Für mehr nimm v3. |
| `"line":15` bei TheoScript | Nur diese Zeile ausbessern. |
| `choose a new output directory` | Jeder Lauf braucht einen neuen Ordnernamen. |
| `define model … before using it` | Modell weiter oben definieren oder Namen der Vorlage prüfen. |
| `unused prototype` · `expected at least one placement` | Das Modell ist festgelegt, steht aber nirgends. `put` ergänzen. |
| `intersection` | Eine Form schneidet sich selbst, etwa ein zum Kreis geschlossenes `tube`. Nimm `hoop` oder `lathe`. |
| `expected UTF-8` | Datei als UTF-8 speichern. |

Exit-Codes: 0 ist in Ordnung, 2 ist eine falsche Eingabe, 3 ein Dateiproblem, 4 ein nicht erreichtes Ziel. Einzelne Dateien mit `-o name.glb` werden ohne Nachfrage überschrieben.

**Windows PowerShell:** Rezepte immer in einfache Anführungszeichen setzen, sonst verschwindet `$name`. JSON und lange Rezepte als Datei übergeben: `theo -f teil.theo`. `printf` gibt es dort nicht, mehrere Zeilen schickst du so: ``"b2`n?b" | theo -i``.

## Für Spiele

- Einzelnes Objekt: `theo game 'REZEPT' -o ORDNER --godot`
- Ganze Szene: `theo script DATEI.ths -o ORDNER --godot-only`. Die drei Dateien gehören zusammen, mit Figuren sind es fünf.
- `--meshopt` macht GLB-Dateien kleiner, aber nicht jedes Programm kann sie öffnen.

Sieh dir das Ergebnis am Ende in der Spiel-Engine an. Licht und Wasser wirken dort anders als im Theo3D-Bild.

## Für Menschen: So bekommt dein Agent diese Anleitung

Leg die Datei in dein Projekt und schreib zum Beispiel:

> Lies KI-ANLEITUNG.md und bau mir mit Theo3D einen Marktstand aus Holz mit Stoffdach. Zeig mir das Bild, bevor du die GLB-Datei speicherst.

Damit er sie immer beachtet, schreib „Für 3D-Modelle gilt KI-ANLEITUNG.md“ in `AGENTS.md` (Codex und andere) oder `CLAUDE.md` (Claude Code). Je genauer du Größe, Stil und Zweck beschreibst, desto weniger Korrekturen braucht es.
