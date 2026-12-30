# Map objects before and after the preview changes

G means the stock map catalogue, including old and custom levels. T means Toolbox and E means an explicit kind in the examples. The exit tool makes exitbutton or a zone. A wall picture uses a textured face. Glass, lifts and doors use mover geometry. The first asset column records the old reader on a game without cleanmesh. The other columns describe the current preview on that game. Paths start at data/mesh_ unless marked @ for data/. Q means the rotation in the map. Y means the map origin after the writer applies its lift. Pose numbers are frames, counted from zero. These checks cover the reader. A matching file alone cannot confirm the size, orientation or pose in play.

| Kind | Found in | Previous model or issue | 0.3.0 preview | Scale | Angle | Skin | Height | Pose |
|---|---|---|---|---|---|---|---|---|
| `addmover` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `airplank` | G | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `alertmonst` | GTE | Box only | Sign | – | Q | – | Y | – |
| `altmetro` | G | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `ambient` | GTE | No model | Sign | – | Q | – | Y | – |
| `ambientsound` | GTE | Box only | Sign | – | Q | – | Y | – |
| `ammo_bloop` | GT | `item/ammo_bloop` | `item/ammo_bloop` | 1 | Q | ammo_bloop | Y | Still |
| `ammo_box` | GT | `item/ammo_box` | `item/ammo_box` | 1 | Q | ammo_box | Y | Still |
| `ammo_flame` | GT | `item/ammo_flame` | `item/ammo_flame` | 1 | Q | ammo_flame | Y | Still |
| `ammo_grenade` | GTE | `item/ammo_grenade` | `item/ammo_grenade` | 1 | Q | ammo_grenade | Y | Still |
| `ammo_grenade3` | GT | `item/ammo_grenade3` | `item/ammo_grenade3` | 1 | Q | ammo_grenade3 | Y | Still |
| `ammo_grenadebox` | GTE | `item/ammo_grenadebox` | `item/ammo_grenadebox` | 1 | Q | ammo_grenadebox | Y | Still |
| `ammo_mach` | GTE | `item/ammo_mach` | `item/ammo_mach` | 1 | Q | ammo_mach | Y | Still |
| `ammo_pistol` | GTE | `item/ammo_pistol` | `item/ammo_pistol` | 1 | Q | ammo_pistol | Y | Still |
| `ammo_remote` | GT | `item/ammo_remote` | `item/ammo_remote` | 1 | Q | ammo_remote | Y | Still |
| `ammo_shell` | GTE | `item/ammo_shell` | `item/ammo_shell` | 1 | Q | ammo_shell | Y | Still |
| `ammo_shell3` | GTE | `item/ammo_shell3` | `item/ammo_shell3` | 1 | Q | ammo_shell3 | Y | Still |
| `ammo_snipe` | GT | `item/ammo_snipe` | `item/ammo_snipe` | 1 | Q | ammo_snipe | Y | Still |
| `ammo_tripmine` | GT | `item/ammo_tripmine` | `item/ammo_tripmine` | 1 | Q | ammo_tripmine | Y | Still |
| `antilight` | GTE | Box only | Sign | – | Q | – | Y | – |
| `armor_high` | GTE | `item/armor_high` | `item/armor_high` | 1 | Q | armor_high | Y | Still |
| `armor_low` | GTE | `item/armor_low` | `item/armor_low` | 1 | Q | armor_low | Y | Still |
| `armor_med` | GTE | `item/armor_med` | `item/armor_med` | 1 | Q | armor_med | Y | Still |
| `armorbonus` | GT | `item/armorbonus` | `item/armorbonus` | 1 | Q | armorbonus | Y | Still |
| `ball` | G | `deco/ball` | `deco/ball` | 1 | Q | ball | Y | Still |
| `balltrigger` | G | Box only | Sign | – | Q | – | Y | – |
| `basketball` | G | `deco/basketball` | `deco/basketball` | 1 | Q | basketball | Y | Still |
| `beachball` | GTE | `deco/beachball` | `deco/beachball` | 1 | Q | beachball | Y | Still |
| `beast_bat` | GTE | `beast/devilbat/devilbat` | `beast/devilbat/devilbat` | 0.6 | Q | devilbat | Y | 20 |
| `beast_bigeye` | GT | `beast/bigeye` | `beast/bigeye` | 1 | Q | bigeye | Y | Still |
| `beast_biginsect` | GT | `beast/biginsect/biginsect` | `beast/biginsect/biginsect` | 2 | Q | biginsect | Y | 10 |
| `beast_bloop` | GTE | `beast/bloop/bloop` | `beast/bloop/bloop` | 1 | Q | bloop_skin | Y | 70 |
| `beast_brainprime` | GT | `beast/brainprime/brainprime` | `beast/brainprime/brainprime` | 1 | Q | brainprime | Y | 20 |
| `beast_brainsucker` | GT | `beast/brainsucker/brainsucker` | `beast/brainsucker/brainsucker` | 1 | Q | brainsucker | Y | 10 |
| `beast_brainsuckerboss` | GT | `beast/brainsuckerboss/brainsuckerboss` | `beast/brainsuckerboss/brainsuckerboss` | 1.2 | Q | brainsuckerboss | Y | 10 |
| `beast_brainsuckinv` | GT | `beast/brainsucker/brainsucker` | `beast/brainsucker/brainsucker` | 1 | Q | brainsucker | Y | 10 |
| `beast_brute` | GTE | `beast/brutex/brutex` | `beast/brutex/brutex` | 1 | Q | brutex | Y | 10 |
| `beast_ceilturret` | GT | `beast/ceilturret/ceilturret` | `beast/ceilturret/ceilturret` | 1 | Q | ceilturret | Y | 0 |
| `beast_creep` | GT | `beast/creep/creep` | `beast/creep/creep` | 1 | Q | creep | Y | 30 |
| `beast_creepboss` | GT | `beast/creep/creep` | `beast/creep/creep` | 1 | Q | creep | Y | 30 |
| `beast_creepsmall` | GT | `beast/creep/creep` | `beast/creep/creep` | 1 | Q | creep | Y | 30 |
| `beast_deepmine` | GT | `beast/deepmine/deepmine` | `beast/deepmine/deepmine` | 1 | Q | deepmine | Y | Still |
| `beast_dino` | GTE | `beast/dino/dino` | `beast/dino/dino` | 1 | Q | dino | Y | 30 |
| `beast_dinoblue` | GT | `beast/dinoalt/dinoalt` | `beast/dinoalt/dinoalt` | 1 | Q | dinoalt | Y | 30 |
| `beast_dinoshade` | GT | `beast/dino/dino` | `beast/dino/dino` | 1 | Q | dino | Y | 30 |
| `beast_dinosmall` | T | `beast/dino/dino` | `beast/dino/dino` | 0.5 | Q | dino | Y | 30 |
| `beast_fembrute` | GTE | `beast/fembrute/fembrute` | `beast/fembrute/fembrute` | 1 | Q | fembrute | Y | 10 |
| `beast_femflame` | GT | `beast/femflame/femflame` | `beast/femflame/femflame` | 1 | Q | femflame | Y | 10 |
| `beast_femhoming` | GT | `beast/femhoming/femhoming` | `beast/femhoming/femhoming` | 1 | Q | femhoming | Y | 10 |
| `beast_feminvis` | GT | `beast/fembrute/fembrute` | `beast/fembrute/fembrute` | 1 | Q | fembrute | Y | 10 |
| `beast_femlaunch` | GT | `beast/femlaunch/femlaunch` | `beast/femlaunch/femlaunch` | 1 | Q | femlaunch | Y | 10 |
| `beast_femmach` | GTE | `beast/femmach/femmach` | `beast/femmach/femmach` | 1 | Q | femmach | Y | 10 |
| `beast_femrocket` | GTE | `beast/femrocket/femrocket` | `beast/femrocket/femrocket` | 1 | Q | femrocket | Y | 10 |
| `beast_femshot` | GTE | `beast/femshotbrute/femshotbrute` | `beast/femshotbrute/femshotbrute` | 1 | Q | femshotbrute | Y | 10 |
| `beast_fishy` | GTE | `beast/fishy/fishy` | `beast/fishy/fishy` | 1 | Q | fishy | Y | 20 |
| `beast_flamebot` | GT | `beast/flamebot/flamebot` | `beast/flamebot/flamebot` | 1 | Q | flamebot | Y | 0 |
| `beast_flamebrute` | GTE | `beast/bruteflame/bruteflame` | `beast/bruteflame/bruteflame` | 1 | Q | bruteflame | Y | 10 |
| `beast_floater` | GTE | `beast/floater/floater` | `beast/floater/floater` | 1 | Q | floater | Y | 30 |
| `beast_frogboss` | GTE | `beast/frogboss/frogboss` | `beast/frogboss/frogboss` | 1 | Q | frogboss | Y | 20 |
| `beast_globule` | GT | `beast/globule` | `beast/globule` | 1 | Q | globule | Y | Still |
| `beast_greenbrute` | GTE | `beast/greenbrute/greenbrute` | `beast/greenbrute/greenbrute` | 1 | Q | greenbrute | Y | 10 |
| `beast_gunbot` | GTE | `beast/gunbot/gunbot` | `beast/gunbot/gunbot` | 1 | Q | gunbot | Y | 0 |
| `beast_hollow` | GTE | `beast/hollow/hollow` | `beast/hollow/hollow` | 1 | Q | hollow | Y | 10 |
| `beast_hunter` | GTE | `beast/hunter/hunter` | `beast/hunter/hunter` | 1 | Q | hunter | Y | 10 |
| `beast_insect` | GTE | `beast/insect/insect` | `beast/insect/insect` | 1 | Q | insect | Y | 10 |
| `beast_invader` | GT | `beast/invader/invader` | `beast/invader/invader` | 1 | Q | invader | Y | 20 |
| `beast_jelly` | GT | `beast/jelly/jelly` | `beast/jelly/jelly` | 1 | Q | jelly | Y | 40 |
| `beast_jumpbrute` | GTE | `beast/jumpbrute/jumpbrute` | `beast/jumpbrute/jumpbrute` | 1 | Q | jumpbrute | Y | 10 |
| `beast_jumpbruteflame` | GT | `beast/jumpbrute/jumpbrute` | `beast/jumpbrute/jumpbrute` | 1 | Q | jumpflame | Y | 10 |
| `beast_jumpbruteinvis` | GTE | `beast/jumpbrute/jumpbrute` | `beast/jumpbrute/jumpbrute` | 1 | Q | jumpbrute | Y | 10 |
| `beast_jumpbrutelaunch` | GT | `beast/launchbrutex/launchbrutex` | `beast/launchbrutex/launchbrutex` | 1 | Q | launchbrutex | Y | Still |
| `beast_jumpbrutemach` | GTE | `beast/jumpmachbrute/jumpmachbrute` | `beast/jumpmachbrute/jumpmachbrute` | 1 | Q | jumpmachbrute | Y | 10 |
| `beast_jumpbruteshot` | GTE | `beast/shotbrutex/shotbrutex` | `beast/shotbrutex/shotbrutex` | 1 | Q | shotbrutex | Y | Still |
| `beast_largebloop` | GT | `beast/megabloop/megabloop` | `beast/megabloop/megabloop` | 1 | Q | megabloop | Y | 20 |
| `beast_launchbot` | GT | `beast/launchbot/launchbot` | `beast/launchbot/launchbot` | 1 | Q | launchbot | Y | 0 |
| `beast_launchbrute` | GTE | `beast/launchbrute/launchbrute` | `beast/launchbrute/launchbrute` | 1 | Q | launchbrute | Y | 10 |
| `beast_lizard` | GT | `beast/rocketbeast/rocketbeast` | `beast/rocketbeast/rocketbeast` | 1 | Q | rocketbeast | Y | 10 |
| `beast_lizardred` | GT | `beast/rocketbeastalt/rocketbeastalt` | `beast/rocketbeastalt/rocketbeastalt` | 1 | Q | rocketbeastalt | Y | 10 |
| `beast_minibloop` | GTE | `beast/minibloop/minibloop` | `beast/minibloop/minibloop` | 1 | Q | minibloop | Y | 5 |
| `beast_minibrute` | GTE | `beast/minigunbrute/minigunbrute` | `beast/minigunbrute/minigunbrute` | 1 | Q | minigunbrute | Y | 10 |
| `beast_monsthand` | GTE | `beast/monsthand/monsthand` | `beast/monsthand/monsthand` | 1 | Q | monsthand | Y | 5 |
| `beast_monsthandleft` | GT | `beast/monsthandleft/monsthandleft` | `beast/monsthandleft/monsthandleft` | 1 | Q | monsthand | Y | 5 |
| `beast_orbbot` | GTE | `beast/orbbot/orbbot` | `beast/orbbot/orbbot` | 1 | Q | orbbot | Y | 0 |
| `beast_plasmbot` | GT | `beast/plasmbot/plasmbot` | `beast/plasmbot/plasmbot` | 1 | Q | plasmbot | Y | 0 |
| `beast_rocketbot` | GT | `beast/rocketbot/rocketbot` | `beast/rocketbot/rocketbot` | 1 | Q | rocketbot | Y | 0 |
| `beast_rocketslug` | GT | `beast/rocketslug/rocketslug` | `beast/rocketslug/rocketslug` | 1 | Q | rocketslug | Y | 10 |
| `beast_rocketslug_small` | GT | `beast/rocketslug/rocketslug` | `beast/rocketslug_alt/rocketslug_alt` | 0.5 | Q | rocketslug_alt | Y | 10 |
| `beast_sawbot` | GTE | `beast/sawbot/sawbot` | `beast/sawbot/sawbot` | 1 | Q | sawbot | Y | 10 |
| `beast_shotbrute` | GTE | `beast/shotbrute/shotbrute` | `beast/shotbrute/shotbrute` | 1 | Q | shotbrute | Y | 10 |
| `beast_skull` | GTE | `beast/skull/skull` | `beast/skull/skull` | 1 | Q | skull | Y | Still |
| `beast_smalleye` | GT | `beast/smalleye` | `beast/smalleye` | 0.5 | Q | smalleye | Y | Still |
| `beast_spiderbomb` | T | `beast/spider/spider` | `beast/spider/spider` | 1 | Q | spider | Y | 30 |
| `beast_spiderclimb` | GTE | `beast/spider/spider` | `beast/spider/spider` | 1 | Q | spider | Y | 30 |
| `beast_spiderfall` | T | `beast/spider/spider` | `beast/spider/spider` | 1 | Q | spider | Y | 30 |
| `beast_splaser` | GT | No model | `test/splaser` | 1 | Q | splaser | Y | 10 |
| `beast_turret` | GT | `beast/turret/turret` | `beast/turret/turret` | 1 | Q | turret | Y | 0 |
| `beast_unclimb` | GT | `beast/uncyb8/uncyb8` | `beast/uncyb8/uncyb8` | 1 | Q | uncyb8 | Y | 27 |
| `beast_undead` | GTE | `beast/uncyb8/uncyb8` | `beast/uncyb8/uncyb8` | 1 | Q | uncyb8 | Y | 27 |
| `beast_wasp` | GTE | `beast/wasp/wasp` | `beast/wasp/wasp` | 1 | Q | wasp | Y | 30 |
| `beast_waspbrute` | GT | `beast/waspbrute/waspbrute` | `beast/waspbrute/waspbrute` | 1 | Q | waspbrute | Y | 45 |
| `beast_waspnest` | GT | `beast/waspnest/waspnest` | `beast/waspnest/waspnest` | 2 | Q | waspnest | Y | Still |
| `beast_waterbeast` | GT | `beast/waterbeast/waterbeast` | `beast/waterbeast/waterbeast` | 1 | Q | waterbeast | Y | 10 |
| `beast_zombiecow` | GT | No model | `test/zombiecow` | 1 | Q | zombiecow | Y | 10 |
| `bouldx` | G | No model | `test/bouldx` | 1 | Q | bouldx | Y | Still |
| `boxmover` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `brainjar` | GTE | No model | `deco/pickledbrain` | 1 | Q | pickledbrain | Y | Still |
| `bubblegen` | GT | No model | Sign | – | Q | – | Y | – |
| `burger` | G | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `cadaver` | GTE | `deco/cadaver` | `deco/cadaver` | 1 | Q | cadaver | Y | Still |
| `camview` | G | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `candy` | GT | `item/candy` | `item/candy` | 1 | Q | candy | Y | Still |
| `closedoor` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `coil` | GTE | `deco/coil` | `deco/coil` + top | 1 | Q | coil | Y | Still |
| `conturret` | G | No model | `beast/turret/turret` | 1 | Q | turret | Y | 0 |
| `conveyor` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `crate` | GTE | `deco/crate` | `deco/crate` | 1 | Q | crate | Y | Still |
| `crategen` | GT | `deco/crate` | Sign | – | Q | – | Y | – |
| `creepcounter` | G | Box only | Sign | – | Q | – | Y | – |
| `creepscreen` | G | Map setting | Sign | – | Q | – | Y | – |
| `deco` | G | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `decocam` | GT | `deco/decocam` | `deco/decocam` | 1 | Q | decocam | Y | Still |
| `decorock` | G | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `decotri` | G | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `destpathvator_stand` | G | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `destpathvator_trig` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `dir` | G | Light marker | Sign | – | Q | – | Y | – |
| `dmonitor` | G | `deco/dmonitor` | `deco/dmonitor` | 1 | Q | dmonitor | Y | Still |
| `doorhack` | G | Box only | Sign | – | Q | – | Y | – |
| `drill` | G | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `emptycrate` | GT | `deco/crate` | `deco/crate` | 1 | Q | crate | Y | Still |
| `endcam` | G | No model | Sign | – | Q | – | Y | – |
| `energydoor` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `energydoor_hidden` | G | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `exit` | T | No model | `door/exitbutton` | 1 | Q | exitbutton | Y | 0 |
| `exitbutton` | G | `door/exitbutton` | `door/exitbutton` | 1 | Q | exitbutton | Y | 0 |
| `exitmap` | G | No body | Sign | – | Q | – | Y | – |
| `exitzone` | G | Box only | Sign | – | Q | – | Y | – |
| `explobarrel` | GTE | `deco/explobarrel` | `deco/explobarrel` | 1 | Q | explobarrel | Y | Still |
| `explocrate` | GT | `deco/explocrate` | `deco/explocrate` | 1 | Q | explocrate | Y | Still |
| `explowall` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `extingusher` | G | `deco/extingusher` | `deco/extingusher` | 1 | Q | extingusher | Y | Still |
| `f11` | G | Light marker | Sign | – | Q | – | Y | – |
| `f13` | G | Light marker | Sign | – | Q | – | Y | – |
| `f5` | G | Light marker | Sign | – | Q | – | Y | – |
| `f8` | G | Light marker | Sign | – | Q | – | Y | – |
| `f9` | G | Light marker | Sign | – | Q | – | Y | – |
| `fakeflare` | GT | No model | Sign | – | Q | – | Y | – |
| `fakemover` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `firebarrel` | GTE | `deco/firebarrel` | `deco/firebarrel` | 1 | Q | firebarrel | Y | Still |
| `firegen` | GT | No model | Sign | – | Q | – | Y | – |
| `fish` | G | `deco/fish` | `deco/fish` | 1 | Q | fish | Y | Still |
| `food_burger` | GTE | `item/food_burger` | `item/food_burger` | 2 | Q | food_burger | Y | Still |
| `food_sixpack` | GTE | `item/food_sixpack` | `item/food_sixpack` | 1 | Q | food_sixpack | Y | Still |
| `food_soda` | GTE | `item/food_soda` | `item/food_soda` | 1 | Q | food_soda | Y | Still |
| `fountain` | G | No model | Sign | – | Q | – | Y | – |
| `fountsmoke` | GTE | No model | Sign | – | Q | – | Y | – |
| `glass` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `grind` | G | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `gun_bloop` | GT | `item/gun_bloop` | `item/gun_bloop` | 1 | Q | gun_bloop | Y | Still |
| `gun_flame` | GT | `item/gun_flame` | `item/gun_flame` | 1 | Q | gun_flame | Y | Still |
| `gun_launcher` | GTE | `item/gun_launcher` | `item/gun_launcher` | 1 | Q | gun_launcher | Y | Still |
| `gun_pistol` | GTE | `item/gun_pistol` | `item/gun_pistol` | 1 | Q | gun_pistol | Y | Still |
| `gun_railgun` | GT | `item/gun_railgun` | `item/gun_railgun` | 1 | Q | gun_railgun | Y | Still |
| `gun_remote` | GTE | `item/gun_remote` | `item/gun_remote` | 1 | Q | gun_remote | Y | Still |
| `gun_shotgun` | GTE | `item/gun_shotgun` | `item/gun_shotgun` | 1 | Q | gun_shotgun | Y | Still |
| `gun_subgun` | GTE | `item/gun_subgun` | `item/gun_subgun` | 1 | Q | gun_subgun | Y | Still |
| `gun_tool` | GT | `item/gun_tool` | `item/gun_tool` | 1 | Q | gun_tool | Y | Still |
| `hardcrate` | GT | `deco/hardcrate` | `deco/hardcrate` | 1 | Q | hardcrate | Y | Still |
| `harddeco` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `hardglass` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `icecube` | G | `deco/icecube` | `deco/icecube` | 1 | Q | icecube | Y | Still |
| `item_armor` | G | `item/removed/item_armor` | `item/armor_med` | 1 | Q | armor_med | Y | Still |
| `item_bluekey` | GTE | `item/item_bluekey` | `item/item_bluekey` | 1 | Q | item_bluekey | Y | Still |
| `item_boot` | GTE | `item/item_boot` | `item/item_boot` | 1 | Q | item_boot | Y | Still |
| `item_burger` | G | `item/removed/item_burger` | `item/food_burger` | 2 | Q | food_burger | Y | Still |
| `item_chocbar` | GTE | `item/item_chocbar` | `item/item_chocbar` | 1 | Q | item_chocbar | Y | Still |
| `item_greenkey` | GTE | `item/item_greenkey` | `item/item_greenkey` | 1 | Q | item_greenkey | Y | Still |
| `item_healthkit` | GTE | `item/item_healthkit` | `item/item_healthkit` | 1 | Q | item_healthkit | Y | Still |
| `item_heart` | GTE | `item/item_heart` (skin missing) | `item/item_heart` | 1 | Q | Red | Y | Still |
| `item_nightvision` | GT | `item/item_nightvision` | `item/item_nightvision` | 1 | Q | item_nightvision | Y | Still |
| `item_redkey` | GTE | `item/item_redkey` | `item/item_redkey` | 1 | Q | item_redkey | Y | Still |
| `item_scuba` | GT | `item/item_scuba` | `item/item_scuba` | 1 | Q | item_scuba | Y | Still |
| `item_sixpack` | G | `item/removed/item_sixpack` | `item/food_sixpack` | 1 | Q | food_sixpack | Y | Still |
| `item_soda` | G | `item/removed/item_soda` | `item/food_soda` | 1 | Q | food_soda | Y | Still |
| `item_vest` | G | `item/removed/item_vest` | `item/armor_med` | 1 | Q | armor_med | Y | Still |
| `jumpblob` | G | `deco/jumpblob` | `deco/jumpblob` | 1 | Q | jumpblob | Y | Still |
| `jumpexplo` | G | `deco/jumpbarrel` | `deco/jumpbarrel` | 1 | Q | jumpbarrel | Y | Still |
| `jumpnode` | GT | No model | Sign | – | Q | – | Y | – |
| `jumpnode_autolink` | GT | No model | Sign | – | Q | – | Y | – |
| `keepdoor` | E | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `keydoor_blue` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `keydoor_green` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `keydoor_red` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `ladder` | G | `deco/ladder` (skin missing) | `deco/ladder` | 1 | Q | ladder | Y | Still |
| `lava` | GTE | Box only | Sign | – | Q | – | Y | – |
| `lensflare` | G | No model | Sign | – | Q | – | Y | – |
| `lowammozone` | GTE | Box only | Sign | – | Q | – | Y | – |
| `makething` | GT | Box only | Sign | – | Q | – | Y | – |
| `maskdeco` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `maskmover` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `metro` | G | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `metronode` | G | No model | Sign | – | Q | – | Y | – |
| `minicomp` | G | `deco/minicomp` | `deco/minicomp` | 1 | Q | minicomp | Y | Still |
| `mirrorzone` | G | Box only | Sign | – | Q | – | Y | – |
| `molecule` | G | `item/molecule` | `item/molecule` | 1 | Q | molecule | Y | Still |
| `moveamb` | G | No model | Sign | – | Q | – | Y | – |
| `moviecam` | G | `deco/moviecam` | `deco/moviecam` | 1 | Q | moviecam | Y | Still |
| `nograv` | T | Box only | Sign | – | Q | – | Y | – |
| `nosoundzone` | GT | Box only | Sign | – | Q | – | Y | – |
| `nuke` | GTE | Box only | Sign | – | Q | – | Y | – |
| `numpad` | G | `door/numpad` | `door/numpad` | 1 | Q | numpad | Y | 0 |
| `officechair` | GTE | `deco/officechair` | `deco/officechair` | 1 | Q | officechair | Y | Still |
| `oil` | GT | `deco/oil` | `deco/oil` | 1 | Q | oil | Y | Still |
| `pathvator` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `pathvator_backforth` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `pathvator_togg` | G | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `plant` | GTE | `deco/plant` | `deco/plant` | 1 | Q | plant | Y | 0 |
| `post` | G | `deco/post` | `deco/post` | 1 | Q | post | Y | Still |
| `powerup_bucket` | GT | `item/powerup_bucket` | `item/powerup_bucket` | 1 | Q | powerup_bucket | Y | Still |
| `powerup_damage` | GTE | `item/powerup_damage` | `item/powerup_damage` | 1 | Q | powerup_damage | Y | Still |
| `powerup_sphere` | GT | `item/powerup_sphere` | `item/powerup_sphere` | 1 | Q | powerup_sphere | Y | Still |
| `prop/barrel` | TE | Plan brushes | Plan brushes | Plan | Plan | Face | Plan | – |
| `prop/beam` | TE | Plan brushes | Plan brushes | Plan | Plan | Face | Plan | – |
| `prop/bench` | TE | Plan brushes | Plan brushes | Plan | Plan | Face | Plan | – |
| `prop/console` | TE | Plan brushes | Plan brushes | Plan | Plan | Face | Plan | – |
| `prop/couch` | TE | Plan brushes | Plan brushes | Plan | Plan | Face | Plan | – |
| `prop/crate` | TE | Plan brushes | Plan brushes | Plan | Plan | Face | Plan | – |
| `prop/lamp` | TE | Plan brushes | Plan brushes | Plan | Plan | Face | Plan | – |
| `prop/pipe` | TE | Plan brushes | Plan brushes | Plan | Plan | Face | Plan | – |
| `prop/rail` | TE | Plan brushes | Plan brushes | Plan | Plan | Face | Plan | – |
| `prop/shelf` | TE | Plan brushes | Plan brushes | Plan | Plan | Face | Plan | – |
| `prop/table` | TE | Plan brushes | Plan brushes | Plan | Plan | Face | Plan | – |
| `qmark` | G | `item/qmark` | `item/qmark` | 1 | Q | qmark | Y | Still |
| `rain` | GT | Box only | Sign | – | Q | – | Y | – |
| `redalert` | G | Box only | Sign | – | Q | – | Y | – |
| `remact` | G | No model | Sign | – | Q | – | Y | – |
| `reset_nogun` | G | No model | Sign | – | Q | – | Y | – |
| `reset_nogun_debug` | G | No model | Sign | – | Q | – | Y | – |
| `roadblock` | G | `deco/roadblock` | `deco/roadblock` | 1 | Q | roadblock | Y | Still |
| `rotate` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `seccam` | G | No model | `deco/dcam` + hold | 1 | Q | dcam | Y | 0 |
| `secret` | GTE | Box only | Sign | – | Q | – | Y | – |
| `setbgm` | GTE | No model | Sign | – | Q | – | Y | – |
| `skulltorch` | G | `deco/skulltorch` | `deco/skulltorch` | 1 | Q | skulltorch | Y | Still |
| `skyhack` | G | Map setting | Sign | – | Q | – | Y | – |
| `smallglass` | G | `deco/barglass` | `deco/barglass` | 1 | Q | barglass | Y | Still |
| `smallpalm` | GTE | No model | `deco/smallpalm_body` + top | 1 | Q | palm | Y | Still |
| `smokebox` | G | Box only | Sign | – | Q | – | Y | – |
| `smokegen` | GTE | No model | Sign | – | Q | – | Y | – |
| `snowman` | G | No model | `@mesh/snowman` | 1 | Q | snowman | Y | Still |
| `soccerball` | G | `deco/soccer` | `deco/soccer` | 1 | Q | soccer | Y | Still |
| `sparker` | GTE | No model | Sign | – | Q | – | Y | – |
| `spec_darkfog` | GT | No model | Sign | – | Q | – | Y | – |
| `spot` | G | Light marker | Sign | – | Q | – | Y | – |
| `standtorch` | G | `deco/standtorch` | `deco/standtorch` | 1 | Q | standtorch | Y | Still |
| `start` | GT | No body | Sign | – | Q | – | Y | – |
| `start_onfloor` | G | No model | Sign | – | Q | – | Y | – |
| `statue` | GTE | `deco/statue` | `deco/statue` | 1 | Q | statue | Y | Still |
| `subcar` | G | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `swingdoor` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `switch_1` | GTE | `door/knob` | `door/knob` | 1 | Q | knob | Y | 0 |
| `switch_3` | GTE | `door/fnswitch` | `door/fnswitch` | 1 | Q | fnswitch | Y | 0 |
| `switch_6` | GTE | `door/pipeswitch` | `door/pipeswitch` | 1 | Q | pipeswitch | Y | 0 |
| `switch_7` | GT | `door/wallswitch` | `door/wallswitch` | 1 | Q | wallswitch | Y | 0 |
| `switch_8` | GTE | `door/button` | `door/button` | 1 | Q | button | Y | 0 |
| `talkscript` | G | No model | Sign | – | Q | – | Y | – |
| `tallpalm` | GTE | No model | `deco/tallpalm_body` + top | 1 | Q | palm | Y | Still |
| `teleport` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `telezone` | GTE | Box only | Sign | – | Q | – | Y | – |
| `timed_trig` | GTE | No model | Sign | – | Q | – | Y | – |
| `toastcounter` | GTE | No model | Sign | – | Q | – | Y | – |
| `toggdeco` | G | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `toilet` | G | `deco/toilet` | `deco/toilet` | 1 | Q | toilet | Y | Still |
| `topfogwater` | GTE | Box only | Sign | – | Q | – | Y | – |
| `topwater` | GTE | Box only | Sign | – | Q | – | Y | – |
| `torchfire` | GTE | No model | Sign | – | Q | – | Y | – |
| `torchfirebig` | GT | No model | Sign | – | Q | – | Y | – |
| `trashbag` | GTE | `deco/trashbag` | `deco/trashbag` | 1 | Q | trashbag | Y | Still |
| `trashcan` | G | `deco/trashcan` | `deco/trashcan` | 1 | Q | trashcan | Y | Still |
| `trashcrate` | GT | `deco/trashcrate` | `deco/trashcrate` | 1 | Q | trashcrate | Y | Still |
| `trig` | GTE | Box only | Sign | – | Q | – | Y | – |
| `trig_multi` | GTE | Box only | Sign | – | Q | – | Y | – |
| `trigcounter` | GTE | No model | Sign | – | Q | – | Y | – |
| `trigexplo` | GTE | No model | Sign | – | Q | – | Y | – |
| `trigquake` | GTE | No model | Sign | – | Q | – | Y | – |
| `trigsmoke` | G | No model | Sign | – | Q | – | Y | – |
| `trigsound` | GTE | No model | Sign | – | Q | – | Y | – |
| `tripmine` | GT | No model | `test/tripmine` | 1 | Q | tripmine | Y | Still |
| `usedoor` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `usedoorstay` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `usemover` | G | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `vator` | GE | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `vator_backforth` | G | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `vending` | GTE | `item/vending` | `item/vending` | 1 | Q | vending | Y | Still |
| `vending2` | GT | `item/vending2` | `item/vending2` | 1 | Q | vending2 | Y | Still |
| `vending3` | GTE | `item/vending3` | `item/vending3` | 1 | Q | vending3 | Y | Still |
| `vending_ammo` | GT | `item/vending_ammo` | `item/vending_ammo` | 1 | Q | vending_ammo | Y | Still |
| `vent` | GT | `deco/vent` | `deco/vent` | 1 | Q | vent | Y | Still |
| `ventrust` | GTE | `deco/vent` | `deco/vent` | 1 | Q | ventrust | Y | Still |
| `vis` | G | Box only | Sign | – | Q | – | Y | – |
| `water` | GTE | Box only | Sign | – | Q | – | Y | – |
| `waterfall` | GTE | No model | Sign | – | Q | – | Y | – |
| `waterplank` | G | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `wgen` | GT | `door/wgen` | `door/wgen` | 1 | Q | wgen | Y | Still |
| `wooddoor` | E | Mover mesh | Mover mesh | Map | Q | Face | Y | Home |
| `xgen` | GTE | `door/xgen` | `door/xgen` | 1 | Q | xgen | Y | Still |
| `zone` | GTE | Box only | Sign | – | Q | – | Y | – |

## How to read the changes

The table preserves the starting point. The editor test checks it against the stock catalogue and Toolbox. The 44 movers use map geometry. For the remaining 263 entries, the archive test built a non-empty picture from a game copy without cleanmesh. This checks that meshes, poses and textures can be read, or that a sign or a furniture preview can be drawn. It does not measure a pixel match.

- Models use the map writer's position and rotation. The optional local scale table takes precedence over the built-in sizes. Actors with skeletons use a still frame. Palms, cameras and coils have two parts.
- A speaker, person, timer, counter or other sign marks logic. Static signs also stand in for fire, spray, flares and other moving effects. The trigger outline still gives its range.
- The heart uses red on the bare mesh. Reflections, transparency, moving attachments, light and changes made by scripts can differ in Play. The game keeps a number of models from startup, including the burger and most brutes. Their skins can still change.
- To repeat the archive test, set `QUARRY_TEST_GAME` to a private copy of the game and `QUARRY_PICTURES` to an existing output folder. Run `cargo test --manifest-path editor/Cargo.toml --lib render_every_kind -- --ignored --nocapture`. The output includes the model bounds. Leave the game and the generated pictures out of the distribution.
