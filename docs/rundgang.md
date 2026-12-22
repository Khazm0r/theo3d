# Rundgang durch die Beispiele

Ausführliche Beispiele für Einzelmodelle, Bilder, Wasser, Licht und automatische Korrekturen. Installiere Theo wie im [README](../README.de.md#installieren) beschrieben und starte die Befehle im Projektordner. Verwende jedes Mal einen neuen Ausgabeordner.

## Modellieren mit Pinseln

Erzeuge mit `theo sculpt -f examples/sculpt/fern-high.json -o farn.html` eine lokale Pinselansicht und öffne die Datei im Browser. Du kannst das Farnrelief mit acht Pinseln bearbeiten oder die Striche direkt in JSON ändern. Die [Anleitung zum Sculpting und Backen](sculpt.md) zeigt, wie die Oberfläche von 81.920 auf 1.280 Dreiecke übertragen wird. Die GLB enthält die Normalmap. Theo zeigt sie in der CPU- und GPU-Vorschau an.

## Die Wassermühle rendern

Wähle einen neuen Ausgabeordner. Die mitgelieferten [Einstellungen](../examples/world/brook-light.json) verwenden 640 × 360 Pixel und acht Samples pro Pixel.

```sh
theo world examples/world/brook.json --preview --device auto --look examples/world/brook-light.json -o mill --stats
```

Öffne das Bild `mill/world.png` und das Modell `mill/world.glb`. Wenn du in einer Kopie der Lichtdatei `time` von `0.25` auf `1.5` setzt und einen neuen Ordner wählst, siehst du die Bewegung von Wasser und Nebel. [Messwerte und Grenzen](ergebnisse-1.3.md).

## Gebrochenes Licht auf dem Grund

Unter der Wasseroberfläche liegt ein [Kompass](../examples/sun-compass.json). Theo berechnet im [Lichtprofil](../examples/looks/sun-compass.json) mit `caustics`, wie die Wellen Sonnenlicht auf dem Grund bündeln. Die hellen Linien heißen Kaustiken.

```sh
theo -f examples/sun-compass.json --look examples/looks/sun-compass.json --device auto --stats -o compass.png
```

Entferne für einen Vergleich nur `caustics` aus einer Kopie des Profils. Der Blick durchs Wasser bleibt gebrochen. Am Schatten und an den Lichtlinien auf dem Zifferblatt erkennst du, wie sich der Weg des Sonnenlichts ändert. [Berechnung und Grenzen](render.md#gebrochenes-sonnenlicht)

## Die GPU ausprobieren

Mit `theo info --devices --check` prüfst du die Strahlenverfolgung an zwei Instanzen eines Würfels. Die [Abendbeleuchtung](../examples/looks/tide-lantern-dusk.json) kombiniert Flächenlichter, Tiefenschärfe, Patina und Klarlack.

```sh
theo -f examples/tide-lantern.json --look examples/looks/tide-lantern-dusk.json --device auto --size 396x480 --samples 8 --stats -o dusk.png
```

Unter `image.renderer.device` steht, welches Gerät das Bild berechnet hat. `auto` wechselt bei Bedarf auf die CPU und nennt den Grund. `--device gpu` verlangt Vulkan mit Ray Queries. Ohne Geräteangabe verwendet Theo die CPU. Die [Anleitung](gpu.md) erklärt Gerätewahl, Genauigkeit, Speichergrenzen und den Build ohne GPU-Unterstützung.

<img src="atelier/tide-lantern-dusk.png" alt="Die verwitterte Laterne im Abendlicht mit warmen Reflexen und blauem Streiflicht" width="370">

## Die Gezeitenlaterne

Die [Laterne](../examples/tide-lantern.json) zeigt drei Profilformen an einem Modell mit 153 Teilen. Ein gebogener Pfad bestimmt die Form des Griffs, ein Querschnitt das gedrehte Dach und eine Folge von Ringen die hohle Glaswand. Die [Lichtdatei](../examples/looks/tide-lantern.json) ergänzt Glasbrechung, Patina und sichtbare Lichtstrahlen. Eine kleine Vorschau genügt für den Einstieg.

```sh
theo -f examples/tide-lantern.json --look examples/looks/tide-lantern.json --size 360x400 --samples 6 -o lantern.png
```

<img src="atelier/tide-lantern.png" alt="Von Theo gerenderte Messinglaterne mit türkisfarbenem Dach und leuchtender Flamme auf Schiefer" width="370">

Die [Anleitung zu Profilen und Licht](profiles.md) erklärt die Parameter sowie die Unterschiede zwischen der PNG-Ausgabe und einem GLB-Export.

## Ein Modell automatisch korrigieren

```sh
theo agent examples/agent/lok.json -f examples/agent/werkstatt.theo --trace -o lok.theo
theo -f lok.theo --look examples/agent/lok.look.json -o lok.glb
theo -f lok.theo --look examples/agent/lok.look.json --size 640x460 --samples 8 -o lok.png
```

Die [Lokomotive](../examples/agent/werkstatt.theo) hat [messbare Ziele und freigegebene Parameter](../examples/agent/lok.json). Theo probiert Änderungen aus, verwirft Rückschritte und schreibt den korrigierten Entwurf. Die Suche läuft lokal ohne Sprachmodell. Beide folgenden Befehle verwenden das korrigierte Modell. Die [Anleitung](../skills/theo/references/agent.md) erklärt Budgets, Wiederaufnahme und offene Ziele.

![Astronomische Uhr aus 239 Teilen mit Messingringen und Planeten](bilder04/himmelsuhr.png)

Die [Himmelsuhr](../examples/himmelsuhr.theo) kombiniert 239 Teile und [neun Werkstoffe](../examples/looks/himmelsuhr.json).
