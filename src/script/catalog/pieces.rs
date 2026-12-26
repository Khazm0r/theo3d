//! Small models with distinct silhouettes, construction details and weathering.
//! Dimensions are in metres. Copy the output of --unpack to change any part.
use super::*;

pub(super) const MATERIALS: &str = r#"mat ThStone b79d81 786554 texture=stone scale=1.6,1.3 detail=stone frequency=4.2 contrast=.58 bump=.22 wear=.6 moss=.17
mat ThCut dcc59d a58b6a texture=stone scale=1.8,1.6 detail=stone frequency=4.6 contrast=.48 bump=.16 wear=.33
mat ThSlate 766556 484037 texture=stone detail=stone frequency=4.9 contrast=.63 bump=.28 wet=.03,.36 wear=.52 moss=.24
mat ThPaver b7a794 807465 texture=stone detail=stone frequency=2.7 rough=.48 contrast=.54 variation=.38 bump=.19 smooth=28 wear=.63 moss=.095
mat ThTile 4b9d98 295f66 texture=stone detail=oxide rough=.48 metal=.27 bump=.19 contrast=.78 wear=.45
mat ThPatina 44968b 815a37 texture=stone scale=2.3,1.9 texels=128 detail=oxide frequency=1.65 rough=.42 metal=.65 contrast=.8 bump=.15 variation=.37 wear=.55
mat ThGilt e8b368 986340 texture=stone rough=.34 metal=.83 detail=oxide contrast=.48 frequency=6.9 bump=.078
mat ThTimber 674533 detail=bark contrast=.64 frequency=4.1 bump=.24
mat ThBark 604331 detail=root frequency=3.1 contrast=.78 bump=.32 smooth=59 moss=.23
mat ThRidge 865838 detail=bark frequency=5.1 contrast=.58 bump=.25 smooth=44
mat ThFir 1c453c detail=foliage rough=.74 bump=.15
mat ThPine 385940 detail=foliage rough=.76 bump=.19
mat ThSnow e3edf1 detail=stone rough=.69 bump=.074 contrast=.18
mat ThMoss 667238 detail=moss contrast=.61 bump=.27
mat ThGlass 254355 rough=.21 metal=.16 glow=.015,.034,.054 detail=oxide contrast=.4 bump=.039
mat ThEmber ffc466 glow=4.6,1.8,.31 rough=.32
mat ThDye 853529 rough=.89 detail=fabric frequency=8 bump=.16 contrast=.47
material ThWater {"color":"88b1b8","roughness":0.095,"smooth":56,"detail":{"pattern":"current","scale":2.5,"bump":0.074,"flow":{"velocity":[0,-1.15,0],"foam":0.23}},"transmission":{"ior":1.333,"amount":0.81,"attenuation":"367d80","distance":0.54,"thickness":0.29,"scatter":"367678"}}"#;

pub(super) const PREFABS: [&str; 17] = [
    "fallen_bell",
    "gate",
    "spire",
    "cloister",
    "lodge",
    "bridge",
    "stairs",
    "paving",
    "oak",
    "fir",
    "root",
    "buttress",
    "river_rock",
    "moss",
    "debris",
    "lamp",
    "leaves",
];

/// Closes the options of a prefab that carries its own light.
pub(super) const LIT: &str = " lit=true";

impl Area {
    pub(super) fn materials(&mut self) -> Result<()> {
        for line in MATERIALS.lines() {
            if !self.overrides.contains(head(head(line).1).0) {
                self.emit(line)?;
            }
        }
        let (a, b, c) = match self.season.as_str() {
            "summer" => ("647f35", "a5ae47", "345337"),
            "winter" => ("989181", "dce4db", "53493b"),
            _ => ("c46523", "e9a43c", "903321"),
        };
        for (name, col) in [("ThLeaf", a), ("ThSun", b), ("ThRust", c)] {
            if !self.overrides.contains(name) {
                self.emit(&format!(
                    "mat {name} {col} detail=foliage frequency=7.1 rough=.68 bump=.17 contrast=.46"
                ))?;
            }
        }
        Ok(())
    }

    pub(super) fn piece(&mut self, name: &str, kind: &str, options: &str) -> Result<()> {
        ident(name)?;
        if let Some(kind) = PREFABS.iter().find(|p| **p == kind) {
            self.known.things.insert(name.to_owned(), kind);
        }
        let q = self.quality;
        let close = matches!(
            kind,
            "fallen_bell"
                | "oak"
                | "buttress"
                | "cloister"
                | "gate"
                | "lodge"
                | "spire"
                | "river_rock"
                | "root"
                | "stairs"
                | "paving"
                | "bridge"
        );
        let (options, lit) = options
            .strip_suffix(LIT)
            .map_or((options, false), |s| (s, true));
        let mut settings = options.to_string();
        let has = |k: &str| options.split_ascii_whitespace().any(|s| s.starts_with(k));
        if close && q != Quality::Blockout && !has("bake=") {
            settings.push_str(" bake=auto");
            if !has("atlas=") {
                let side = match kind {
                    "fallen_bell" | "cloister" | "lodge" => q.pick(0, 512, 1024),
                    "river_rock" => q.pick(0, 256, 512),
                    "gate" | "oak" => 512,
                    "paving" => q.pick(0, 128, 256),
                    _ => q.pick(0, 256, 512),
                };
                settings.push_str(&format!(" atlas={side}"));
            }
        }
        self.emit(&format!("model {name}{settings}"))?;
        let fine = q == Quality::Hero;
        let detail = q != Quality::Blockout;
        let grain = q.pick(3, 6, 11);
        let bark = q.pick(9, 17, 29);
        let arc = q.pick(4, 8, 13);
        let round = q.pick(8, 14, 24);
        let tiles = q.pick(5, 10, 16);
        let rows = q.pick(2, 4, 7);
        let roof = format!("rows={rows} cols={tiles} trim=Bronze");
        let lace = format!("tracery={detail} stones={arc} sides={round} trim=ThCut");
        match kind {
            "fallen_bell"=>{
                let sides=q.pick(32,84,156);
                let motifs=q.pick(4,8,10);
                let filigree=if fine {" filigree=Bronze"}else{""};
                // Mouth rests on the local ground plane. The broken clapper
                // hangs on a separate shank, pulled down by gravity.
                self.emit(&format!("  bell ThPatina 6 10.1 waist=.202 trim=ThGilt sides={sides} motifs={motifs} crack=302{filigree} rot=-36,0,-42 at=0,0,3.54
  lathe Bronze .9,1,1.02 .06,0 .53,.08 .94,.49 1.09,.98 .96,1.53 .46,2.44 .31,2.86 .05,2.86 sides={sides}
  tube Bronze .9,1,3.68,.29 1.16,1.53,5.97,.27 3.32,3.73,10.94,.34 steps=2 sides={round}
  hoop ThGilt .9,1,2.05 1.09 .061"))?;
                if detail {
                    self.emit("  hoop ThGilt .9,1,1.86 1.07 .029
  hoop ThGilt .9,1,3.5 .46 .068
  tube ThGilt 0,-1.09,1,.031 0,-.96,1.51,.03 0,-.47,2.45,.017 at=.9,1,1.02 repeat=9 spin=40
  leaf ThGilt 0,-1.06,1.09 .37,-.7,1.79 .2 normal=0,-1,0 at=.9,1,1.02 repeat=9 spin=40
  leaf ThGilt 0,-1.09,1.04 -.37,-.73,1.7 .21 normal=0,-1,0 at=.9,1,1.02 repeat=9 spin=40")?;
                }
                if fine {
                    self.emit("  ivy ThLeaf/ThRust/ThMoss 5.19,1.02,6.12,.06 5.51,.72,4.35,.043 5.45,.48,3.22,.025 5.31,.29,2.04,.01 leaves=36 size=.16")?;
                }
            }
            "cloister"=>{
                self.emit(&format!("  arcade ThCut/ThStone 2 2.64 2.47 rise=2.14 depth=.62 rim=.218 {lace}
  box ThStone 2.64,1.62,4.94 5.53,4.19,.33
  arcade ThStone/ThCut 3 1.76 1.91 rise=1.48 depth=.34 rim=.143 glass=ThGlass {lace} at=0,.31,5.08
  roof ThTile/ThTile/ThPatina 5.85 2.45 1.55 at=-.29,-.48,8.69 gable=true {roof}
  wall ThStone/ThSlate 6 9 .9,.563,.47 at=-.07,3.14,-.037 wear=.48"))?;
                if detail {
                    self.emit("  box ThCut 2.64,-.39,4.81 5.57,.13,.14
  box ThCut 2.64,-.39,5.09 5.57,.19,.09
  box ThStone 2.64,1.56,8.67 5.61,4.11,.22
  banner ThDye .68 2.12 at=2.64,-.49,4.97 wind=.35 folds=7 fray=.44 trim=ThGilt
  beam Bronze 2.09,-.51,5.06 3.19,-.51,5.06 .06 .09
  lantern ThEmber .92 at=1.32,.56,3.24 trim=Bronze ribs=7
  tube Iron 1.32,.56,3.91,.039 1.32,.56,4.83,.039")?;
                }
                if fine {
                    self.emit("  ivy ThLeaf/ThRust/ThSun .44,-.28,8.84,.045 .47,-.39,7.73,.038 .09,-.41,6.79,.031 -.17,-.37,5.27,.018 leaves=31 size=.19
  ivy ThMoss/ThLeaf 4.68,-.58,5.16,.037 5.09,-.55,4.76,.033 5.31,-.42,3.26,.012 leaves=23 size=.19
  hoop ThGilt 0,0,0 .186 .029 at=.88,.076,6.79 rot=90,0,0 repeat=3 by=1.76,0,0
  beam Bronze .88,.07,5.21 .88,.07,7.85 .037 .05 repeat=3 by=1.76,0,0")?;
                }
            }
            "gate"=>{
                self.emit(&format!("  arcade ThStone/ThSlate 1 5.4 4.36 rise=3.77 depth=1.2 rim=.44 {lace} at=-2.7,0,0
  wall ThStone/ThCut 3 12 .68,.73,1.32 at=2.86,-.61,-.12 wear=.52
  wall ThStone/ThCut 3 12 .68,.73,1.32 at=-4.89,-.61,-.12 wear=.57
  box ThCut 0,0,8.84 10.25,1.63,.32"))?;
                if detail {
                    self.emit("  arcade ThCut 4 2.3 1.18 rise=1.62 open=true at=-4.6,0,8.97 trim=ThStone
  banner ThDye .85 3.5 at=-3.86,-.83,8.91 folds=6 wind=-.21 trim=ThGilt fray=.46 repeat=2 by=7.72,0,0
  ivy ThLeaf/ThRust 1.87,-.92,9.12,.07 2.7,-.85,7.42,.064 3.43,-.75,6.68,.039 3.56,-.68,5.11,.01 leaves=41 size=.22")?;
                }
            }
            "spire"=>{
                self.emit(&format!("  lathe ThStone 0,0,0 .12,-.14 2.74,-.14 2.64,.52 2.03,.82 1.85,6.19 2.26,6.33 2.27,6.62 .12,6.63 sides=12
  arcade ThCut 1 2.29 1.88 rise=1.6 point=.84 depth=.28 at=-1.145,-1.145,6.61 {lace}
  cone ThTile 0,0,13.2 2.57 6 top=.087 sides={round}
  cylinder ThCut 0,0,10.27 2.37 .356 sides={round}
  cylinder ThStone 0,0,8.28 1.28 3.35 sides=12
  orb ThGilt 0,0,16.3 .26,.26,.38 sides={round}"))?;
                if detail {
                    self.emit("  hoop ThGilt 0,0,10.76 2.32 .063
  hoop ThGilt 0,0,11.06 2.22 .047
  banner ThDye .92 3.53 at=0,-2.36,6.57 trim=ThGilt fray=.24
  ivy ThLeaf/ThMoss -1.32,-1.75,6.76,.044 -1.26,-1.67,4.84,.04 -1.14,-1.72,3.27,.014 leaves=37 size=.2")?;
                }
            }
            "lodge"=>{
                self.emit(&format!("  wall ThStone/ThCut 8 7 .655,.435,.39 at=0,0,-.1 wear=.31
  box ThStone 2.62,2.11,1.41 5.19,3.63,3.02
  roof ThTile/ThPatina 5.83 2.47 2.11 at=-.32,-.53,3.12 gable=true {roof}
  beam ThTimber -.15,-.14,3.02 5.39,-.14,3.02 .22 .24
  box ThTimber 0,-.035,1.51 .16,.23,3.11 repeat=5 by=1.31,0,0
  box ThTimber 2.62,-.06,1.11 1.23,.154,2.22
  box ThGlass 1.02,-.069,1.6 .94,.14,1.37 repeat=2 by=3.2,0,0
  wall ThSlate/ThStone 2 6 .35,.355,.61 at=.47,2.14,3.56"))?;
                if detail {
                    self.emit("  beam ThTimber .51,-.18,.92 1.53,-.18,.92 .119 .145 repeat=2 by=3.2,0,0
  beam ThTimber 1.02,-.18,.91 1.02,-.18,2.32 .066 .069 repeat=2 by=3.2,0,0
  beam ThTimber .51,-.18,1.63 1.53,-.18,1.63 .052 .061 repeat=2 by=3.2,0,0
  beam ThTimber .51,-.18,2.36 1.53,-.18,2.36 .084 .104 repeat=2 by=3.2,0,0
  beam ThRidge 2.11,-.143,.09 2.11,-.143,2.22 .104 .11 repeat=6 by=.202,0,0
  lantern ThEmber .58 at=3.42,-.39,1.99 trim=Bronze
  ivy ThLeaf/ThMoss .31,-.5,3.21,.04 .05,-.36,2.43,.03 .19,-.21,1.16,.018 leaves=23 size=.15")?;
                }
            }

            "fir"=>{
                let tiers=q.pick(5,9,13);
                let arms=q.pick(4,7,9);
                let pairs=q.pick(1,1,2);
                let snow=if self.season=="winter"{" snow=ThSnow"}else{""};
                self.emit(&format!("  fir ThPine/ThFir 11.6 tiers={tiers} arms={arms} pairs={pairs} stem=ThBark{snow}"))?;
            }
            "oak"=>{
                let forks=q.pick(1,3,5);
                let leaves=q.pick(3, 5, 9);
                self.emit(&format!("  root ThBark/ThRidge 0,0,-.52,1.28 .39,.1,1.63,.88 -.18,.13,4.78,.74 .55,.45,7.56,.55 -.62,.69,10.21,.25 ribs={grain} sides={bark} twist=87 moss=ThMoss
  branch ThBark .04,.07,4.04,.58 -1.53,.1,5.51,.41 -2.52,.19,7.96,.29 -3.58,.65,9.23,.09 sides={round} forks={forks} reach=1.84 repeat=3 spin=114
  branch ThRidge .36,.09,1.75,.49 1.07,.19,.56,.37 1.96,.43,.28,.21 3.04,.79,-.08,.06 sides={round} repeat=5 spin=73
  crown ThLeaf/ThRust/ThMoss -.62,.69,10.21 2.48 twigs=9 leaves={leaves} stem=ThRidge
  crown ThLeaf/ThRust/ThSun -3.58,.65,9.23 1.97 twigs=8 leaves={leaves} stem=ThRidge repeat=3 spin=114"))?;
                if fine {
                    self.emit("  root ThBark/ThRidge .31,-.42,3.98,.38 .66,-.63,1.61,.39 .97,-.89,.57,.26 2.01,-1.47,.04,.16 2.96,-1.35,-.11,.037 ribs=7 forks=3 reach=.86 moss=ThMoss
  ivy ThMoss/ThLeaf -.19,-.66,6.32,.031 -.34,-.53,4.45,.029 -.58,-.38,3.21,.02 -.48,-.41,2.54,.014 leaves=28 size=.24")?;
                }
            }
            "buttress"=>{
                self.emit(&format!("  root ThBark/ThRidge 0,0,-.46,1.52 .36,.03,2.69,1.12 1.69,.2,5.72,.91 3.65,.71,8.37,.78 6.09,1.18,9.78,.56 9.91,.54,10.76,.18 ribs={grain} sides={bark} twist=86 moss=ThMoss
  branch ThBark/ThRidge .22,.16,2.81,.68 1.61,.02,3.94,.52 3.86,.24,7.63,.41 6.01,1.11,9.78,.16 sides={round}
  branch ThBark/ThRidge .23,-.33,1.81,.67 .99,-.69,.63,.54 1.89,-1.36,.16,.29 3.64,-1.41,-.09,.07 sides={round}"))?;
                if detail {
                    self.emit("  root ThRidge/ThBark .11,-1.24,.21,.53 -.17,-.91,2.31,.45 1.81,-.43,5.06,.39 3.67,-.03,8.61,.24 6.23,.81,9.96,.12 ribs=7 twist=-69 fibres=9
  ivy ThLeaf/ThRust 4.07,.12,9.12,.069 3.52,-.03,8.53,.059 3.16,-.26,7.49,.044 3.18,-.34,6.41,.016 leaves=33 size=.27")?;
                }
            }
            "root"=>{
                let fibres=q.pick(1,7,18);
                self.emit(&format!("  boulder ThSlate .59,.46,.39 at=1.34,.13,.19 sides={round}
  boulder ThStone .32,.42,.3 at=2.14,-.38,.066 sides={round}
  root ThBark/ThRidge 0,0,-.29,.49 .58,-.22,.37,.45 1.13,-.31,.63,.33 1.96,.1,.36,.25 2.68,.37,.19,.18 3.71,.56,-.11,.046 ribs={grain} fibres={fibres} twist=-86 sides={bark} around=auto forks=4 reach=.92 moss=ThMoss flatten=.2"))?;
                if fine {
                    self.emit("  root ThRidge/ThBark .7,-.36,.51,.18 1.09,-.57,.35,.14 2.06,-.21,.25,.089 2.73,-.17,-.01,.026 ribs=5 around=auto forks=3 floor=-.025 reach=.52")?;
                }
            }
            "river_rock"=>{
                let layers=q.pick(1,2,4);
                self.emit(&format!("  boulder ThSlate/ThStone 1.32,1.04,.83 sides={round} layers={layers} at=0,0,.26 wear=.34
  boulder ThSlate .74,.81,.56 at=-.78,-.44,.2 sides={round}
  boulder ThStone .48,.39,.33 at=.26,-.97,.11 sides={round}"))?;
                if detail {
                    self.emit("  fern ThLeaf/ThMoss .64 at=-.39,-1.01,.14 pairs=6 fronds=6
  ivy ThMoss/ThLeaf -.31,-.41,.99,.032 -.16,-.84,.77,.027 .32,-.96,.52,.014 .38,-1.02,.16,.008 leaves=18 size=.136")?;
                }
            }
            "moss"=>{
                let pairs=q.pick(3,5,8);
                self.emit(&format!("  fern ThMoss/ThLeaf .65 fronds=7 pairs={pairs} stem=ThRidge
  fern ThMoss/ThRust .48 fronds=5 pairs={pairs} at=.21,.09,0
  spray ThMoss/ThMoss/ThSun 17 .37,.24,.082 .128,.088,.061 tilt=37 sides=5 at=0,0,.063"))?;
            }
            "leaves"=>self.emit("  leaf ThLeaf -.17,-.04,0 .02,.07,.012 .068
  leaf ThRust 0,-.05,0 .094,-.054,.01 .057
  leaf ThLeaf -.124,-.18,.01 -.081,-.1,.003 .046
  leaf ThSun .11,.054,0 .154,.19,.017 .065
  leaf ThRust -.22,.04,.005 -.31,.11,.013 .072
  leaf ThSun .28,-.089,.014 .21,.031,.01 .052")?,
            "debris"=>self.emit("  boulder ThSlate .216,.129,.117 at=-.21,.1,.074
  boulder ThStone .117,.104,.09 at=.11,-.04,.041
  spray ThStone/ThCut/ThSlate 12 .51,.32,.034 .094,.064,.043 tilt=29 sides=5 at=0,0,.032")?,
            "paving"=>self.emit("  box ThSlate 2.7,1.5,-.203 5.4,3,.235
  paving ThPaver/ThStone/ThPaver/ThSlate/ThPaver 6 4 .9,.75,.19 joint=.013 chip=.018 wear=.71")?,
            "stairs"=>{
                let extra=if detail {" litter=ThLeaf/ThSun/ThRust leaves=7"}else{""};
                self.emit(&format!("  stairs ThPaver/ThStone 9 2.43 .344 rise=.158 bend=18 rail=both every=2 height=.76 post=.092 trim=ThCut{extra}"))?;
            }
            "bridge"=>self.emit(&format!("  bridge ThStone/ThSlate 2 3.15 .68 depth=2.69 pier=.52 rise=1.12 rim=.164 rail=true trim=ThCut stones={arc} at=-3.15,0,-.35"))?,
            "lamp"=>self.emit(&format!("  lathe ThSlate 0,0,0 .02,-.05 .31,-.05 .31,.18 .19,.27 .11,.32 .09,2.1 .18,2.14 .18,2.24 .02,2.24 sides={round}
  hoop ThGilt 0,0,.26 .2 .029
  hoop ThGilt 0,0,2.11 .16 .021{}
  lantern ThEmber .88 at=0,0,2.19 ribs=7 trim=Bronze{}",
                if self.uses("lamp"){"\n  usable lamp"}else{""},
                if lit {"\n  glow 0,0,2.6 power=6 range=11 color=ffbe78 radius=.29 flicker=.06"}else{""}))?,
            _=>return Err(error(format!("unknown prefab {kind}, use theo spec areas"))),
        }
        self.emit("end")
    }
}
