# Theo · Bisherige Kurzsprache

Unmarkierte Eingaben und `v1;` verwenden diese Syntax. Für benannte Parameter, Ausdrücke, Instanzen, mehrere Schnitte und Fasen mit zwei Breiten siehe [Theo v3](v3.md). `--plan` wandelt auch alte Kurzprogramme in einen geordneten JSON-Plan um.

`theo spec` druckt die Kurzreferenz. Einzelne Themen lassen sich mit `theo spec b wheel ops` auswählen. Neben den Formen gibt es `io`, `ops`, `split`, `repair`, `bevel`, `csg`, `stats` und `stream`. Ein Argument, eine UTF-8-Datei mit `-f` oder stdin enthält den Auftrag. Die Erweiterung `.theo` ist eine Konvention. In einfachen Shell-Anführungszeichen bleiben Variablenzeichen und Befehlsgrenzen erhalten.

## Aufbau

```text
Programm  = [Einheit] Folge von Anweisungen, getrennt durch ; oder Zeilenumbruch
Einheit   = m | cm | mm
Teil      = [name:] (Form | $vorlage) {Teilung} [Fase] {Transformation} {Muster}
Vorlage   = name= (Form | $vorlage) {Teilung} [Fase] {Transformation}
Teilung   = /A B
Fase      = %A B Breite
Abschluss = (+ | & | -) [Fase]
Muster    = !N [Verschiebung | Drehung] | !N^ [Drehung] Verschiebung | ~Achsen
```

`#` beginnt einen Kommentar bis zum Zeilenende. Leerzeilen und leere Anweisungen sind erlaubt. Parameter sind positionsabhängig. Nur hintere Parameter dürfen wegfallen. Dezimalpunkt und Exponenten sind erlaubt, etwa `.25`, `-2.5e-3`. Für Zähler nur Dezimalziffern verwenden. Zahlen untereinander durch ASCII-Leerraum trennen. Zwischen Befehlszeichen und erster Zahl ist kein Abstand nötig.

Bezeichner verwenden 1–64 ASCII-Buchstaben, Ziffern, `_` oder `-`. Eine Vorlage muss vorher definiert sein und erzeugt selbst keine Teile. Muster beim Verwenden der Vorlage angeben. Zwischen Vorlagennamen und einer folgenden Drehung steht ein Leerzeichen, denn `$stift rz45` und `$stiftrz45` haben verschiedene Namen. Namen der erzeugten Teile sind eindeutig. Ohne Namen vergibt Theo `p0`, `p1` usw. nach dem laufenden Teileindex. Ein benanntes Muster erzeugt `name_0`, `name_1` usw. Baugruppen hängen einen weiteren nullbasierten Index an. Das Längenlimit gilt auch nach dem Anhängen.

## Grundformen

Rechtshändig, Z nach oben, Winkel in Grad. Ohne Angabe gelten Meter. Als erste Anweisung ist einmalig `mm`, `cm` oder `m` erlaubt. `mm;b1000 500 250` ergibt einen Quader mit 1 × 0,5 × 0,25 m. Die Einheit betrifft alle Längen einschließlich verschobener Positionen, Schrittweiten und Standardmaße. Winkel, Anzahlen und Skalierungsfaktoren bleiben unverändert. Messwerte und Export beziehen sich immer auf Meter.

Grundformen sind um den Ursprung zentriert. Die Rotationsachse ist Z. Die erste Umfangsrichtung ist +X. Radien reichen bis zu den Polygonpunkten. Die Werte nach `=` sind Standardwerte, die Eingabe selbst verwendet nur die Zahlen.

| Eingabe mit Defaults | Bedeutung und Grenzen | Dreiecke |
| --- | --- | ---: |
| `b` oder `b1` oder `b1 1 1` | Würfel mit Seitenlänge 1 oder Quader mit vollen Längen X Y Z | 12 |
| `c1 2 32` | Zylinder, Radius R, Höhe H, Segmente N | 4N |
| `k1 2 0 32` | Kegel, R unten, H, R oben ≥ 0, N | 2N bei Spitze, sonst 4N |
| `s1 32 16` | UV-Kugel, R, N, Pol-zu-Pol-Intervalle M ≥ 2 | 2N(M−1) |
| `i1 2` | Ikosaederkugel, R, Unterteilungsstufe L von 0 bis 7 | 20·4ᴸ |
| `a1 4 32 8` | Kapsel, R, Gesamthöhe H > 2R, N, Intervalle M ≥ 1 pro Halbkugel | 4NM |
| `p1 .75 2 32` | Rohr, Außenradius R > Innenradius r > 0, H, N | 8N |
| `t1 .25 48 12` | Torus, Abstand R der Rohrmitte zur Achse, Rohrradius r < R, N, Rohrsegmente M ≥ 3 | 2NM |

Maße sind positiv und endlich, soweit keine Ausnahme genannt ist. Umfangssegmente N von 3 bis 2.048. M bis 2.048. Zusätzlich gilt das Szenenbudget. Für eine Kugel mit dem Durchmesser als Gesamthöhe `s` anstelle einer Kapsel einsetzen. Die UV-Kugel bezeichnet die Breiten- und Längengradtopologie. Für [texturierte Modelle](bilder.md) erzeugt Theo beim Rendern und beim gestalteten glTF-Export eigene UV-Koordinaten.

## Eine Kante halbieren

`b/0 1` setzt einen Punkt in die Mitte der Kante zwischen den nullbasierten Punkten 0 und 1. Beide angrenzenden Dreiecke werden geteilt. Ergebnis pro Teilung ist ein zusätzlicher Punkt mit dem nächsten freien Index und zwei zusätzliche Dreiecke. `b/0 1/0 8` teilt die erste Hälfte erneut. Der Würfel hat dann zehn Punkte und 16 Dreiecke. Bei einem Quader liegen 0–3 unten und 4–7 oben, in beiden Ebenen nacheinander bei den XY-Vorzeichen −−, +−, ++ und −+.

Die Punkte müssen im aktuellen Netz verbunden sein. Ihre Reihenfolge spielt keine Rolle. Nur einzelne Grundformen und daraus erzeugte Vorlagen vor ihrer ersten Transformation sind zulässig. Muster danach angeben. Die Teilung einer Diagonale in einer ebenen Fläche verändert auch dort die Dreiecksaufteilung. Sie erzeugt keine Fase.

## Eine Kante anfasen

`b2%0 1 .25` nimmt an der Kante zwischen den Punkten 0 und 1 auf beiden Seiten 0,25 m zurück. `theo 'b2' -m edges` zeigt die konvexen 90°-Kanten als Indexpaare. Für die Fase brauchen beide Enden freie, senkrechte Abschlussflächen. Eine Hilfsdiagonale ist keine solche Kante. Die Breite muss positiv und kleiner als die kürzeste angrenzende Strecke sein. Die endgültige Prüfung erfasst auch Selbstkontakte.

Pro Grundform ist eine Fase nach allen Teilungen und vor der ersten Transformation erlaubt. Die Breite steht in der Eingabeeinheit. Bei `mm;b60 40 30%4 5 8` sind es 8 mm. Eine spätere nicht gleichmäßige Skalierung verändert auch die Fase. Ein Beispiel steht in [fase.theo](../../../examples/fase.theo).

## Zwei Körper kombinieren

Der Abschluss steht als letzte eigene Anweisung im Programm. Nach Expansion müssen genau zwei geprüfte Teile vorliegen. Ihre Reihenfolge bestimmt A und B. Ohne Abschluss bleibt es eine normale Baugruppe mit möglichen Überlappungen. Verkettete Mengenoperationen unterstützt diese Version noch nicht.

| Auftrag | Bedeutung | Abfrage |
|---|---|---|
| `b2;b2@x1;+` | Vereinigung | `-m v` ergibt `12.0` |
| `b2;b2r45;&` | Gemeinsames Material | `-m kind` ergibt `"single"` |
| `b2;c.5 4;-` | Zylinder aus Quader schneiden | `-m g` ergibt `1` |
| `b2;b;-` | Geschlossene Kammer | `-m v` ergibt `7.0` |
| `b2;b1 4 4;-` | Quader in zwei Stücke teilen | `-m components` ergibt `2` |
| `b2;b2@x2;&` | Reiner Flächenkontakt | `-m kind` ergibt `"empty"` |
| `b2;b2@2 2 0;+` | Nur eine gemeinsame Kante | `-m kind` ergibt `"touching"` |

Bei `empty` und `touching` sind Messungen möglich. Für den Export braucht Theo eine reguläre Materialgrenze. `-m contact` beschreibt die Eingaben, `-m kind` das Ergebnis. `theo 'b2;b1 1 4;-' -m edges` bestimmt die aktuellen Indizes nach dem Schnitt. `b2;b1 1 4;-%0 1 .125` fast die Ergebnis-Kante an. Das ist nur bei `single` möglich. Auf die Indizes in den ursprünglichen Operanden darf man sich nach einer Mengenoperation nicht verlassen.

## Operationen in Ausführungsreihenfolge

| Eingabe | Wirkung |
| --- | --- |
| `@1 2 3` oder `@z.5` | Verschieben um XYZ oder entlang einer Achse |
| `r10 20 30` | Rechtshändig zuerst um die globale X-, dann Y-, dann Z-Achse drehen |
| `rx90`, `ry-30`, `r45` | Einzelachse, `r45` bedeutet `rz45` |
| `*2`, `*2 1 .5`, `*x-1` | Gleichförmig, pro Achse oder nur eine Achse skalieren. Kein Faktor null. Negative Faktoren spiegeln. Die Orientierung bleibt nach außen gerichtet. |
| `!8` | Acht Kopien insgesamt, gleichmäßig um Z einschließlich der Ausgangslage |
| `!5@x2` | Fünf Kopien insgesamt, mit Schritt 2 m entlang X |
| `!4ry15` | Vier Kopien bei 0, 15, 30, 45 Grad um Y |
| `!3r10 0 45` | Winkel der Kopie i sind i·(10,0,45) in XYZ-Reihenfolge |
| `!12^ry30@z5` | Zwölf Kopien auf einem Kreis um Y mit Radius 5 m. Die erste sitzt bei Z=5, jede weitere 30 Grad weiter. Alle behalten ihre Ausrichtung, wie die Gondeln eines Riesenrads. |
| `!8^@x5` | Acht aufrechte Kopien, gleichmäßig auf einem ganzen Kreis um Z |
| `~x` | Behalte die Ausgangslage und ergänze die Spiegelung an X=0. `*x-1` spiegelt dagegen den vorhandenen Körper. |
| `~xy` | Erst die X-Kopie, dann beide an Y=0 spiegeln. Vier Teile. Jede Achse pro Gruppe höchstens einmal. |
| `!3@x2!2@y4` | Drei Kopien entlang X, dann die gesamte Reihe entlang Y wiederholen. Sechs Teile. |

Drehung und Skalierung beziehen sich auf den Weltursprung. `b@x2r90` landet bei Y=2. `br90@x2` landet bei X=2. Muster stehen am Schluss und haben 2–256 Kopien. Das jeweils nächste Muster vervielfältigt das bisherige Ergebnis. Der erste Musterindex läuft am schnellsten, die ID erhält einen gemeinsamen fortlaufenden Index. Das Produkt aller Anzahlen einschließlich der Baugruppenteile unterliegt dem Teilelimit. Für einen Ring zuerst den Radius als Versatz angeben, z. B. `c.1@x2!8`. Ohne Versatz können sich Kopien überdecken. Es gibt keine implizite Vereinigung.

## Baugruppen

Die Befehle erzeugen geordnete Teilelisten. Transformationen hinter der Baugruppe wirken auf alle Teile. Die nachfolgenden Formeln beschreiben die vom Generator berechneten Standardwerte, die Sprache selbst wertet keine mathematischen Ausdrücke aus.

| Parameterfolge | Konstruktion |
| --- | --- |
| `deck W=2 H=1 T=.1 legR=.05 inset=.1 D=W N=32` | Platte W×D×T über vier zylindrischen Stützen. Füße bei Z=0, Plattenunterseite bei H. Stützenachsen jeweils um inset vom Rand eingerückt. Zuerst Platte, dann Stützen in den Quadranten ++, −+, −−, +−. |
| `rail posts=4 R=.1 H=1 T=.1 pitch=1 D=pitch margin=pitch N=32` | Mittige Leiste der Breite `(posts−1)·pitch + 2·margin`, Tiefe D und Dicke T. Darüber 1–255 Zapfen mit Höhe H, aufsteigend entlang X. |
| `wheel R=1 T=R/4 barW=T/4 spokes=8 hub=R/4 inner=R−T barD=T/2 N=32` | Erst Ring und Nabe der axialen Dicke T, dann 1–254 Speichen ab +X. Breite barW und axiale Tiefe barD. Die Speichen reichen zwischen den nominellen Radien hub und inner. |
| `axle R=.5 L=4 collarR=1 T=.25 inset=T/2 N=32` | Zylinder der Länge L mit zwei symmetrischen Stellringen der Dicke T. Der Abstand von der Stirnfläche zum äußeren Ringende ist inset ≥ 0. Zuerst Welle, dann Ring bei negativem und positivem Z. |

Stützen müssen auf die Platte passen. Bei `rail` müssen Tiefe und Teilung mindestens dem Zapfendurchmesser entsprechen, der Seitenrand mindestens dem Radius. Für das Rad gelten `0 < hub < inner < R`, `barW ≤ 2·hub` und `barD ≤ T`. Die Stellringe verlangen `T + inset ≤ L/2` und `collarR > R`. Die Regeln ersetzen keine Passungsprüfung der polygonal abgetasteten Kontaktflächen.

## Beispiele zum direkten Einlesen

```theo
# Rohr mit acht Köpfen. Die Vorlage selbst erzeugt kein Teil.
ring:p.25 .12 .06 64
kopf=k.022 .024 .019 6
schraube:$kopf@.188 0 .042!8
```

```theo
# Zwei parallele Radreihen
rad=wheel.29 .08 .025 10 .065 .247 .032 60rx90
links:$rad@-.58 .56 .29!2@x1.16
rechts:$rad@-.58 -.56 .29!2@x1.16
```

Mehr zu [JSON, Diagnosen und Ausgabe](protokoll.md).
