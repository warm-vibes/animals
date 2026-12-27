# Engine of Ecosystem

`Engine of Ecosystem` is a Godot 4.6 ecosystem simulation prototype focused on simulation-first gameplay: deterministic ticking, hybrid FSM + utility-based agent AI, terrain-aware navigation, telemetry, and debug tooling.

The current build simulates a continuous 2D world with biomes, obstacles, grass regrowth, fixed water sources, herbivore herds, predator hunting, carcass scavenging, reproduction, aging, camera follow modes, minimap navigation, telemetry exports, built-in headless tests, and camera-driven LOD for interactive play.

## Current Build

- Godot version: `4.6`
- Main scene: `res://scenes/main/main.tscn`
- Headless scene: `res://scenes/main/headless_runner.tscn`
- Default seed: `3`
- Tick rate: `18` ticks per second
- World size: `19440 x 10935`, an island whose land is the old `14400 x 8100` rectangle (`terrain.island`)
- Initial population (`world.spawns`): `240` deer in `12` herds, `24` foxes, `72` grouse in `12` flocks,
  `40` hares in `10` groups; wolves `0` unless the setup asks. In the configs and the code the species
  ids are `herbivore` (deer), `predator` (fox), `scavenger` (grouse), `hare` and `wolf`
- Water: natural bodies from `world.water_bodies` - 3 lakes, 3 marshes, 8-18 ponds (x1.22 on the
  island) and 7 streams; with them off, as in the scenarios, round watering holes from
  `world.water_generation` at 0.45 per million square units. Ponds fill in spring and dry in summer
  (`world.water_levels`)
- Terrain: meadow, forest, drought, swamp, cliff and dense forest biomes, obstacles, rivers with fords,
  the sea round the island

## Core Systems

- Deterministic fixed-step simulation with seeded RNG
- JSON-driven configuration for world, species, balance, and debug settings
- Hybrid AI pipeline: top-level FSM plus utility-based action selection inside active states
- Procedural terrain grid with biome-specific move cost and forage multipliers
- Obstacle generation and terrain-aware pathfinding
- Renewable grass resource grid linked to terrain productivity
- Spatial grid acceleration for proximity queries
- Herbivore behavior: `alive/panic/dead` AI states with utility-driven graze, drink, rest, explore, herd join, and flee actions; a herd takes fright together and runs for one point (`herd.flight`), and remembers its pastures season by season (`herd.migration.seasonal`)
- Predator behavior: `alive/engaged/dead` AI states with utility-driven hunt, scavenge, drink, rest, investigate water, pair cohesion, and patrol actions; mates hunt as a pair, one driving and one cutting the prey off (`hunt.pair`), and pairs hold territories round their dens (`territory`)
- Weather in spells of 40 s (clear, rain, downpour, fog, snow in winter, heat in summer), drawn on the map and named in the season bar; it fills or dries the ponds, speeds or slows the grass, and dims sight and slows pace, evened out so each season keeps its averages (`world.weather`; off in the scenarios)
- Hares: small grass-eaters living alone, quick to breed and short-lived, quick on the dash; foxes' second prey (`species.hare`; a setup option, on by default, off in the scenarios)
- The world is an island (`terrain.island`; off in the scenarios): sea all round, nobody comes or leaves, a species lost is lost for good; the sea is salt, rivers run down to it, and the map is 1.35x the land so the land is what the old rectangle was
- Rivers with fords (`terrain.rivers`; a setup option, on by default, off in the scenarios): deep water blocks the way but for shallow fords, and the banks never run dry
- Ponds are water, not ground (`terrain.ponds`): animals go round them and drink from the shore, nothing grows in a pond's bed but its shores are wet meadows, and as a pond falls its bed comes out and greens over
- Water in natural shapes, each world its own (`world.water_bodies`; off in the scenarios): two or three long, winding lakes with bays that shoal in summer but never dry, small irregular ponds that dry in late summer, marshes walked through slowly and drunk from anywhere, and streams running from springs on high ground down to the lakes and rivers, crossed anywhere and never dry
- Wolves, off unless the setup asks: packs on large territories that hunt together, fanning out to both sides of the prey (`hunt.pack`)
- Lifecycle rules: hunger, thirst, energy depletion, predation, old age
- Carcass lifecycle with feeder reservation and meat depletion
- Runtime telemetry, charts, event log, agent inspector with utility scores, overlays, minimap
- Tile-based terrain rendering and animated sprite agents drawn through MultiMesh batches
- Camera-driven interactive LOD for distant agents

## Art Assets

Terrain tiles and agent sprites are driven by `data/config/visuals.json`, which maps biomes,
obstacles, animation rows and frame sizes onto the atlases under `assets/`. Swapping in a
different art pack means replacing the PNGs and editing that manifest - no code changes.

The animal sheets, the props atlas and the UI skin are composited from CraftPix packs by the
scripts in `tools/`, and the top-down style uses the CC0 Kenney roguelike pack. Each species'
carcass sheet is built from its own animal sheet by `tools/build_carcass_atlases.py`: the frame
its death animation ends on, then the same body opened and picked to the bones, in all four
directions, without a blow and after a kill. The orthogonal and isometric terrain atlases, the
shared fallback carcass sheet and the shadow blob are still placeholders generated by
`tools/generate_placeholder_atlases.py`, which also documents the geometry a replacement pack
has to match:

- `assets/tiles/terrain_atlas.png` - 6 tiles of 32px in one row: meadow, forest, drought, swamp,
  cliff, dense_forest
- `assets/sprites/<species>_atlas.png` - 32px frames, 4 per row, 5 rows in order
  `idle`, `walk`, `run`, `eat`, `dead`
- `assets/sprites/<species>_carcass_atlas.png` - 32px frames, 3 stages across (whole, opened,
  bones), 8 rows down: south, north, west, east without a blow, then the same after a kill
- `assets/sprites/carcass_atlas.png` - 3 frames of 32px: fresh, picked, bones; for a species
  without a sheet of its own

Regenerate them with:

```sh
python3 tools/generate_placeholder_atlases.py
python3 tools/build_carcass_atlases.py
```

### Source art packs

The CraftPix source packs are not in the repository: their license lets the game use the art
but forbids redistributing the source files. Only the atlases composited from them are tracked.
To rebuild those atlases, download each pack into the folder whose `SOURCE.md` names it:

- `assets/craftpix/` - Free Top-Down Hunt Animals Pixel Sprite Pack, read by `tools/build_pack_atlases.py`
- `assets/craftpix-net-200380-free-pixel-art-plants-for-farm/` - Free Pixel Art Plants for Farm, read by `tools/build_prop_atlas.py`
- `assets/craftpix-net-255216-free-basic-pixel-art-ui-for-rpg/` - Free Basic Pixel Art UI for RPG, read by `tools/build_ui_theme.py`

Each folder keeps a `.gdignore`, so Godot neither imports the raw files nor exports them with the
game.

`.gitignore` keeps new copies out of commits, but older local history may still hold them. A
`pre-push` hook refuses any push that would put CraftPix source files on the remote; install it
once per clone:

```bash
cp tools/git-hooks/pre-push "$(git rev-parse --git-common-dir)/hooks/pre-push"
```

## Run

### Interactive Scene

1. Open the project in Godot.
2. Run the project, or open `res://scenes/main/main.tscn`.
3. The main menu opens first. `Сценарии` lists the worlds with a goal («Первая зима», the
   first game with hints, «Долгая сушь», «Слишком много лис»), each with its brief; `Новая симуляция` (the sandbox) reveals the setup options,
   `Продолжить` resumes the latest autosave (a scenario's or the sandbox's, whichever was
   written last; each keeps its own two slots), and `Помощь` describes the controls
   and the mechanics. Nothing is simulated until a run is started.
4. Press `Tab` to show or hide the HUD. The HUD starts hidden by default and
   scrolls when its contents outgrow the window.

### The island on a server

`docker compose up` runs the island as a public service, all of it Rust (`rust/`): one endless world for everyone
(`island-world`), a server that keeps it, takes payments and talks to Telegram (`island-cast`), and a page that is
also a Telegram Mini App (`rust/web/`), whose picture and music are the same Rust compiled to WASM (`island-web`,
`island-draw`, `island-sound`). The server does not send video to the page. Every two seconds it writes where the
animals are into small files that never change, and each viewer's own device draws them with the game's sprites -
so a viewer costs about a kilobyte a second, and any cache can stand in between. Video is made only for platforms,
and for the player at `/tv/` where the admins have opened it, by the same renderer feeding ffmpeg, to the addresses
the admins give in the page's «Эфир» sheet. Viewers vote on the weather, back a kind and take wards for free; for Telegram Stars they order a
power (`island-world/src/power.rs`): it never finishes a kind, and is refunded when it cannot be carried out.
`.env`: `BOT_TOKEN`, `ADMIN_IDS`, `PUBLIC_ORIGIN`, and `TWITCH_CHANNEL` and `CHANNEL_ID` until the admins name the channels in the page.
With `TON_ADDRESS` (the owners' address; the server holds no key and never sends) the plain web page, and never the Mini App,
also takes TON once an admin sets the rate in the «Эфир» sheet; `TON_API` and `TON_API_KEY` name the indexer asked what came
(toncenter's v3 unless given). What is sent too little or too late stays its donor's credit. Orders in TON are counted by
the visitor's address, which the proxy in front must tell in `X-Forwarded-For`; untold, only all of them together are held back.
The living cards are put away by the row `deck` = `off` in the table `kv` of `orders.db`: none is shown, sold or told of, and what is paid for already is carried out.
A `world.bin` the server cannot read is set aside beside it as `world.bin.<time>.bad` and a new world begins; orders are in `orders.db` and go on.
The orders are kept in `orders.db` with a log beside it (`orders.db-wal`): copy it with `sqlite3 orders.db ".backup …"`, or both files with the server stopped.
The posts to the Telegram channel and the evening letters are off until an admin turns them on in the «Эфир» sheet.
The code on the video and every link carry where they were met (`?startapp=tv`, `ch_<post>`, `r_<friend's code>`), kept
with each viewer the first time; links open the island at once when the bot has a Main Mini App (BotFather), else by
way of the bot's chat. While a Twitch channel is named its chat votes for free (`!дождь`, `!2`, `!олени`). The «Эфир»
sheet also sets each power's price, with no deploy, and shows the week's newcomers by where they came from. The Godot game takes no part in the service but its pictures
(`assets/sprites`, `assets/tiles/props_atlas.png`).

### Living Reserve (stream)

«Трансляция» in the start menu (or `Godot --path . -- --reserve`) starts the living reserve: a
world for a stream whose viewers act on it from the Twitch, YouTube and Telegram chats - taking
animals under care by the names they have (`!имя`, `!отпустить`), voting on the weather (`!1 !2 !3`), the steward's powers for the herd
on screen, backing a species' fund. The reserve is an island, sea all round: no animal comes from
outside, and a species lost does not come back. A reserve begun before the island keeps its old
rectangle (a world's map lives in its save); `--fresh` starts an island. The camera directs itself; the reserve saves to its own slots and goes on from them (`--fresh` for a
new world). The game reads the chats itself, set up in the «Трансляция» wizard (the bot's token and
groups, the Twitch channel, the YouTube key and live link, OBS steps for macOS and Windows; kept in
`user://stream.json`); `docs/STREAMING.md` is the admin's guide. `tools/stream_bridge/bridge.py`
still carries a chat in from another machine. Settings: `data/config/reserve.json`.

### Headless Scene

1. Open `res://scenes/main/headless_runner.tscn`.
2. Configure `total_ticks`, `seed_override`, and `export_on_finish` in the inspector.
3. Run the scene. It executes the simulation, prints a summary, optionally exports telemetry, and quits automatically.

### Built-In Tests

Run the internal AI and simulation regression suites from the project folder, through the
shared queue (see «Heavy runs and the shared queue» below):

```sh
scripts/dev/heavy.sh /Applications/Godot.app/Contents/MacOS/Godot --headless --path . res://scenes/tests/test_runner.tscn
```

The runner exits `0` when every check passes and `1` when any suite reports a
failure, so it can gate a script or a CI step directly.

Read that exit code from the Godot process itself. Piping the command anywhere -
`| tail`, `| grep`, `| tee` - makes `$?` the status of the last command in the
pipeline instead, which reports success even when tests fail:

```sh
# Wrong: $? belongs to tail, so a failing suite still looks like a pass.
scripts/dev/heavy.sh /Applications/Godot.app/Contents/MacOS/Godot --headless --path . res://scenes/tests/test_runner.tscn | tail -5; echo $?

# Right: redirect to a file, check the status, then read the output.
scripts/dev/heavy.sh /Applications/Godot.app/Contents/MacOS/Godot --headless --path . res://scenes/tests/test_runner.tscn > tests.log 2>&1; echo $?
```

### Heavy runs and the shared queue

Every Godot batch run - the test suite, an audit, a probe, a capture, a benchmark, `--import`, an
export - goes through `scripts/dev/heavy.sh`. It queues the command in the machine-wide pool of
[heavy](https://github.com/mokevnin/heavy): two slots shared with every project on this laptop that
uses it (lottery-bot's `scripts/heavy.sh` takes the same ones), so a dozen agent sessions take turns
instead of all simulating at once. After ten minutes without a slot the command runs anyway; without
heavy installed it runs at once. The exit status is the command's own.

```sh
scripts/dev/heavy.sh /Applications/Godot.app/Contents/MacOS/Godot --headless --path . --import
heavy --status                            # who holds the machine slots
heavy --pool animals-user-data --status   # who holds the test lock
```

- The test suite, `check_save.gd` and `check_autosave.gd` first take the single slot of pool
  `animals-user-data`: every checkout of the project shares one `user://` folder, and two suites at
  once overwrite each other's saves. The next one waits up to 20 minutes
  (`HEAVY_USER_DATA_TIMEOUT`, seconds) and then fails with status 75 instead of running into the
  first one's files.
- `run_p0_matrix.sh`, `run_p3_matrix.py` and `audit_matrix.py` queue each Godot run on its own, so
  more `--jobs` than slots only line runs up. On a free machine `HEAVY_SLOTS=4` in front of the
  runner lets four go at once.
- The queue limits how many heavy runs share the machine; it does not give one of them the whole
  machine. Timings (the P0 matrix, the soak) still need the load checked first (`uptime`). The
  ecology audits are deterministic: under load they only run slower.
- In Claude Code sessions a `PreToolUse` hook, `~/.claude/hooks/animals-heavy-guard.sh` (its cases:
  `animals-heavy-guard.test.sh` beside it), stops a Godot batch command that skips the queue.
  Interactive launches (`Godot --path .`, `-- --reserve`, the editor) and `--version` pass. Start a
  long queued run in the background: the wait for a slot counts against the shell's timeout.
- Settings: `HEAVY_SLOTS` (2), `HEAVY_TIMEOUT` (600 s), `HEAVY_ON_TIMEOUT` (`run`), `HEAVY_LOG`
  (`$TMPDIR/heavy.log`, one JSON line per queued run with how long it waited and ran).

## Controls

- `Esc`: open or close the pause menu (on the setup screen it does nothing)
- `F11`: full screen on or off; «Настройки» in the pause menu and on the setup screen also sets
  the size of the interface (75-125 %), saved in `user://settings.cfg`
- `F1`: open or close the help screen
- `L`: open or close the chronicle («Летопись»): the selected animal's family, the records and
  how each species' inherited traits have moved
- `P`: photo mode - the world without the interface, a PNG of the screen or a 10-second GIF
  (640 px wide, 15 frames a second), saved to Pictures/Engine of Ecosystem; `H` hides its bar,
  `Esc` or `P` leaves it
- `F12`: switch developer mode; in it `Tab` shows or hides the developer panel and charts
- `F10` (living reserve only): stand the reserve upright, 9:16 for phones, or lay it down again
- `F`: toggle follow on the selected agent
- `Q`, `E`, `R`: aim «Водопой», «Повести стадо» or «Отстрел» - those the world offers (also the
  buttons at the bottom centre); left click where, right click or `Esc` to stop aiming
- `Следить за стадом` on the herd card: follow the selected animal's herd
- `W`, `A`, `S`, `D`, or the pointer resting at the window's edge: pan camera
- Mouse wheel / trackpad pinch: zoom
- Mouse wheel over the developer panel: scroll the panel
- Middle mouse drag / trackpad pan: pan camera
- Left click on world: select nearest agent and switch follow mode to `Agent`
- Drag or click on minimap: move camera
- Manual pan input while following: clear follow mode

## HUD Features

The interface is in Russian throughout. From the bar at the top left you can:

- pause or resume the simulation
- switch speed between the configured speeds
- switch on the layers of the map: grass, danger (where predators have struck), chases and, in a world with them, territories (each den's ring: held by a pair, by one, or by none)
- open the help screen

Every animal has a name, from a list for its species and sex («Ветка», «Рыжик»), and a family:
the selected animal's card at the bottom left names it, links its mother and father, and counts
its children, its living descendants and its generation. Under what it is doing the card says
why, in the AI's own reasons put into words: «Почему: перестала пастись — наелась; жажда, вода
рядом». «Закрепить» on the card keeps the
animal in a list at the top left wherever it goes, asleep far away or dead - up to eight; a
click there brings the camera to it. A grazer or a scavenger also gets its herd's card above
its own: how many there are, near and far, how many are young,
how fed, watered and rested they are, whether anything is hunting them, what they lost last,
and a button to follow the herd; the head count's tooltip gives its members' mean traits.

Animals differ, and pass it on. Each inherits four traits against its species - speed, sight,
appetite and lifespan - and the card names the two it differs in most, «Черты: скорость −7 %,
аппетит +4 %», with all four in the tooltip. A young one takes its parents' mean and changes a little; every advantage
costs - a fast animal tires and hungers sooner, a far-sighted one hungers a little, a quick
metabolism starves sooner but fills up sooner, a long life grows up late and breeds less
often - so a species
settles where its world pushes it rather than climbing to the limit. Selection works in
sleeping sectors too: hunters there take the slow and short-sighted first. The chronicle's
«Черты» draws each species' means since the world began. Per species in `species.<id>.traits`.

Developer mode (`debug.developer_mode`, or `F12` while playing) puts the developer panel and the
charts behind `Tab`, in place of the bar. From there you can also:

- single-step one tick
- switch follow mode between off, the animal and its herd
- inspect the selected animal's AI: state, current action, decision reason and utility scores
- review recent events
- toggle LOD on or off
- toggle every layer: biomes, obstacles, carcasses, paths, densities, water and the AI's own
- export telemetry snapshots and event logs

Above the minimap an event feed tells what happens to the animals you are looking at, in short
lines with the time of day and the place: a kill in view with both names, a calf born in the
selected herd, the death of a pinned animal far away, a herd splitting, a kill by a pair of foxes
or a pack of wolves, a pair taking a territory and a young one setting out to find its own, a
herd going back to its season's pasture. Everything else on the
map is summed up once a minute; a click on a line takes the camera there.

«Летопись» (L, or the button on the bar) shows an animal's family three generations deep -
grandparents, parents, its young, alive or not - where a click on a relative takes the camera to
it, and the records: the oldest alive, the longest lives, the largest living families and the
best hunters, how each species' inherited traits have moved, and every season's summary. The
card's «родословная» link opens it on that animal.

When a pinned animal dies, or the selected one, or one that held a record, it gets an epitaph:
how long it lived, its young and its living descendants, its kills, how and where it died. It
stays on a card at the right for a few seconds - «Где это» takes the camera there - and in
the feed in gold, and the dead pinned row keeps it as a tooltip.

When a season ends, a card at the right sums it up for eight seconds: how many of each species
there are and by how much that changed, the young born, the dead by cause, the season's best
hunter by name, the ponds that dried, and whether it was a drought year:

```
Итоги лета · год 2 · засуха
Олени 278 (+38) · лисы 41 (−6) · тетерева 118 (+12)
Родились: 74 оленёнка, 12 лисят, 40 птенцов
Погибли: хищники — 31, голод — 9, жажда — 4, старость — 38
Лучший охотник: лис Рыжик — 5 добыч
Пересохли Тихая заводь, Кривой брод и ещё 3 водоёма
```

Its «Летопись» button opens «Сезоны» in the chronicle, which keeps every season the world has
had, newest first, under the one still going.

Every watering hole has a name, and so has every district of the map, after what grows there:
«Тихая заводь», «Ольховый бор», «Совиное болото». The feed says where things happen («у Тихой
заводи», «на Медовом лугу»), the names stand on the map - the ponds' once you zoom in, the
districts' from further out - and the minimap names the place under the cursor.

Always on screen during play, in Russian: the season and the clock at the top, and under
them how the land is doing - per species how many there are and which way the number is
going, how many are close to starving or to dying of thirst, how many were killed in the last
minute, and how much grass each biome has left. A figure turns amber when it is worth a look
and red when it is bad.

The map itself shows what the ecology is doing, with no overlay switched on:

- the ground is tinted by how much grass each cell holds, from bare earth through dry straw to
  lush green, and worn paths show where animals keep walking
- watering holes are drawn on the ground, with depth, foam and a sandy shore, and on the minimap;
  as one dries it shrinks towards its middle, leaving its muddy bed, and the feed says so
- biomes fray into each other at their borders in pixel steps instead of meeting along the
  terrain grid's square cells
- an animal that dies in view falls through its death frames, with a red flash when it was
  killed, and leaves its own body where it fell, which is opened and picked to the bones as it
  is eaten; a kill throws up a burst of dust
- at night the animals, trees and bodies darken with the ground
- trees, bushes and flowers sway in the wind, a gust running across the field; stones keep still
- animals running in a chase, hunter and prey, kick up dust behind them, spray in a pond
- a young animal born in view grows in over a ring of light and a few sparkles

## Telemetry Exports

Exports are written to `user://exports` by default:

- `metrics_<timestamp>_seed_<seed>.csv`
- `metrics_<timestamp>_seed_<seed>.json`
- `events_<timestamp>_seed_<seed>.csv`
- `events_<timestamp>_seed_<seed>.json`
- `summary_<timestamp>_seed_<seed>.json`

The summary includes population metrics, death causes, hunt success, carcass metrics, blocked terrain ratio, and LOD counters.
The metrics carry, per species, how many animals are at risk of starvation (`starvation_risk_<species>_count`) and of thirst (`thirst_risk_<species>_count`); death events carry the herd the animal belonged to (`data.group_id`, -1 for none) and the age it died at (`data.age`); a kill in a sleeping sector credits one of the hungry hunters there (`data.killer_record_id`, `killer_sex`, `killer_species`). Births carry the newborn's sex (`data.sex`); a birth or a death in a sleeping sector, which has no `agent_id`, carries the animal's id as `data.record_id` and a birth its mother's as `data.mother_id`; a herd split names the herd it came out of and how many left (`data.group_id`, `data.moved`).

## Configuration

- `data/config/world.json`
  World size, tick rate, terrain generation, navigation limits, water sources, spawn counts
- `data/config/species.json`
  Movement, perception, metabolism, feeding, reproduction, and aging for each species
- `data/config/balance.json`
  Shared thresholds, herd weights, hunt rules, carcass behavior, lifecycle rules, AI selector tuning, evaluator weights, stats sampling
- `data/config/debug.json`
  Developer mode, HUD defaults, UI refresh cadence, overlays, export directory, interactive LOD
  tuning
- `data/config/visuals.json`
  Sprite atlases and animation rows, the projection, the grass ramp and trails on the ground
  (`ground`), the watering holes (`water`) and the event effects (`effects`). The simulation
  reads only `props` from it, to place the scenery
- `data/config/powers.json`
  The player's powers: charges and cooldowns, and each power's own settings
- `data/config/scenarios.json`
  Scenarios: a world with a goal - the setup options and config patch it is played with, the
  herd that is the player's, the goals and the powers it allows
- `data/config/presets.json`
  Setup-screen option groups. Each option is a config patch deep-merged over the base
  configs, so adding a group here adds a row to the setup screen with no code change
- `data/config/help.json`
  Sections of the in-game help screen, as BBCode. Adding a section here adds a button
  to that screen with no code change
- `data/config/reserve.json`
  The living reserve: its world and species patches, powers, chat commands, votes, teams, viewer
  names and the director camera

## System Map

The game is one Godot process with two threads. The main thread draws and listens; the
simulation runs on one worker thread that alone owns the live world, and only snapshots and
deltas come back. Orders from the player and from stream chats go the other way, as queued
commands. The full map, with the world's own systems, is in
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md#system-map).

```mermaid
flowchart LR
  cfg[("data/config/*.json<br/>+ presets, scenarios")] --> loader[ConfigLoader]
  loader --> mgr

  subgraph main["Main thread"]
    ui["MainController<br/>HUD, camera, minimap, renderers"]
    story["StoryBook<br/>names, lineage, records, chronicle"]
    reserve["ReserveSession<br/>Telegram, Twitch, YouTube chats"]
    save[("SaveSystem<br/>user:// slots")]
  end

  subgraph sim["Simulation"]
    mgr["SimulationManager<br/>clock, commands, LOD focus"]
    worker["SimulationWorker<br/>worker thread"]
    world["WorldState<br/>terrain, water, grass, climate"]
    agents["Agents + FSM/utility AI"]
    stats["StatsSystem + TelemetryLogger"]
  end

  ui -- "commands: powers, pause, speed" --> mgr
  reserve -- "chat commands" --> mgr
  mgr -- "step" --> worker --> world --> agents
  agents -. "EventBus events" .-> worker
  worker -- "snapshots, deltas, events" --> mgr
  mgr --> stats
  mgr -- "tick_completed, world_event" --> ui
  ui -- "each tick's events" --> story
  stats -- "exports" --> exp[("user://exports")]
  ui <--> save
```

## Project Structure

```text
scenes/main/            main.tscn (the game), headless_runner.tscn
scenes/tests/           test_runner.tscn, the built-in suites
scripts/core/           SimulationManager, SimulationWorker, ConfigLoader, EventBus, SaveSystem,
                        ScenarioRunner, PlayerCommands, SpeciesRegistry, headless runners
scripts/world/          WorldState and what it owns: terrain, island mask, water bodies and
                        levels, grass, climate, weather, fear and trail fields, territories,
                        scenery, spatial grid, the player's state
scripts/agents/         agent base, deer, foxes, grouse, hares; perception, steering, breeding,
                        inherited traits
scripts/agents/ai/      FSM states, actions, the utility selector, per-species AI, evaluators/
scripts/stats/          stats sampling, telemetry export, the performance window
scripts/story/          names, lineage, family tree, records, epitaphs, seasons, trait history
scripts/reserve/        the living reserve: chat readers, commands, votes, viewers and wards
scripts/ui/             the main controller and everything drawn: HUD, cards, chronicle, minimap,
                        renderers, photo mode, stream wizard, director camera
scripts/dev/            probes, audits, captures, benchmarks, matrix runners, heavy.sh
scripts/tests/          test_runner.gd and *_tests.gd
data/config/            the JSON configs (see Configuration)
assets/                 atlases, tiles, UI skin; CraftPix sources stay out of git
tools/                  atlas builders, git hooks, the stream bridge
docs/                   architecture, streaming guide, audits and verification reports
```

## Documentation

- [Architecture Overview](docs/ARCHITECTURE.md), with the full system map
- [Living reserve on a stream: the admin's guide](docs/STREAMING.md)
- [Living reserve: the chat bridge from another machine](tools/stream_bridge/README.md)
- [Audit, September 2026](docs/AUDIT_2026-09.md); reports under `docs/verification/` and `docs/audit/`

## Seasons and the Day/Night Cycle

The world runs a clock. A day is 120 seconds of simulated time, a season is one day, and a
year is four seasons - 480 seconds, or eight minutes at 1x and under a minute at 10x. It is
configured entirely in `data/config/world.json` under `climate`, and `"enabled": false` turns
the whole thing off.

Three things move with it, multiplied together from the season and the time of day:

| | winter | night |
| --- | --- | --- |
| grass regrowth | x0.40 | unchanged |
| metabolism | x1.15 | x0.85 |
| eyesight | x0.90 | x0.55 |

Eyesight means eyesight: a herbivore's predator detection and a predator's prey detection
shrink after dark, but the radii an animal searches for water and grass with do not. Those are
memory, not sight, and shrinking them would strand herds from water. Animals go blind at
night, not amnesiac.

Water runs out. Every watering hole fills in spring and goes down through the summer, drunk
down by the herds that use it: a small pond a herd drinks from dries by late summer, the others
shrink, and about one year in four is a drought year when the small ponds dry on their own and
many more with them. Autumn and winter rains fill them again, so the dry spell runs from late
summer into early autumn. Animals walk past a dry pond to the nearest one that holds water,
sleeping herds too, and a herd leaves green ground whose water has gone.

Young are born from late winter to midsummer, most of them in spring, and none in autumn:
deer have one or two fawns, twins more often than not, foxes litters of three or four, grouse
broods of four to six. Grouse live on carrion and breed only when fed, so their season is
longer, from midwinter to late summer. Every young of the year has to get through its first
winter. Each female's season opens on her own day and closes on her own day, so births come
over weeks, not in one wave (`world.climate.breeding_curve`, `species.<id>.breeding`).
A doe, a hen or a vixen needs strength to breed, which she has for a short while after a
meal; a male needs only to be grown, fed, watered and rested since his last young
(`reproduction.male_energy_threshold`), and deer and grouse look for a mate across the whole
herd or flock, not only nearby (`reproduction.herd_mates`). Foxes keep to their pairs. A fox
turns from a prey grown rare to the common one: when deer are few among the grouse, it notices
a deer only close by, and sleeping packs catch fewer of them (`balance.prey_switching`), so the
last of a species gets the respite to come back. Grouse flocks divide past twenty birds,
as deer herds do past forty (`species.<id>.herd.split_size`); left whole they drew together
over the years into one flock, and one lean season for it cost every grouse a year's young.

Herbivores also bed down. `rest` gains a weight proportional to how deep the night is and
`explore` takes the matching penalty, so idle herds settle at dusk and move again at dawn -
while hunger still outscores both, so a hungry animal grazes in the dark. Predators get no
such bias, which is what makes the shrunken herbivore vision worth something.

The clock is a pure function of elapsed simulation time rather than accumulated state, so
saves carry it for free and loading resumes at the same season and hour.

## P0 performance verification

The benchmark scripts load the same preset bundle as the setup screen and write
machine-readable JSON. A headless LOD run represents the whole-map overview;
the LOD-off run is its full-fidelity control:

```bash
scripts/dev/heavy.sh /Applications/Godot.app/Contents/MacOS/Godot --headless --path . \
  --script res://scripts/dev/headless_benchmark.gd -- \
  topdown_kenney large balanced true /private/tmp/animals-lod.json 90 600 1337

scripts/dev/heavy.sh /Applications/Godot.app/Contents/MacOS/Godot --headless --path . \
  --script res://scripts/dev/headless_benchmark.gd -- \
  topdown_kenney large balanced false /private/tmp/animals-full.json 90 600 1337
```

The complete 3-size x 5-population x 2-style windowed matrix runs each case
three times at 1600x900 logical resolution and combines the reports:

```bash
scripts/dev/run_p0_matrix.sh /private/tmp/animals-p0-matrix 3 720 1337
```

Each run waits for its own slot in the shared queue. The runner pauses two
seconds between fresh Godot processes by default to limit thermal carry-over
(`COOLDOWN_SECONDS=0` disables it). `standard-acceptance.json`
is the release gate for balanced, few-predator, and small-herd presets;
`extreme-report.json` keeps the same uncensored timing and dropped-time fields for
large herds and many predators.

The worker soak enforces a minimum 30-minute measured interval after warmup:

```bash
scripts/dev/heavy.sh /Applications/Godot.app/Contents/MacOS/Godot --path . \
  --script res://scripts/dev/worker_soak.gd -- \
  topdown_kenney large balanced /private/tmp/animals-soak.json 1800 1337
```

The 30-minute soak and the complete 90-run matrix are release gates. Short P0
regression runs should be made without unrelated CPU-heavy jobs so the report
describes this build rather than external contention. The queue does not see to
that: it still lets one other heavy run share the machine, so check the load first.

## P1 obstacle and depth verification

`ScenerySystem` owns the authoritative, seeded records for props. Trees and
stones use their base radius for collision; bushes remain passable but add move
cost and sight attenuation. Movement and interpolation sweep the animal body,
and `SceneSpriteBatch` packs props, living species and carcasses into one atlas
and sorts them by projected ground position.

The focused visual scene places animals before and behind solids, inside a bush,
and at the same depth as another species and a carcass. Run it once per style:

```bash
scripts/dev/heavy.sh /Applications/Godot.app/Contents/MacOS/Godot --path . \
  --script res://scripts/dev/p1_visual_audit.gd -- \
  topdown_kenney /private/tmp/animals-p1-visual 1337

scripts/dev/heavy.sh /Applications/Godot.app/Contents/MacOS/Godot --path . \
  --script res://scripts/dev/p1_visual_audit.gd -- \
  isometric_craftpix /private/tmp/animals-p1-visual 1337
```

## P2 chase and escape verification

Fleeing herd animals rank seven headings against every visible predator, keep
their chosen route for the configured commitment window, and prefer reachable
positions that break sight. A predator that loses sight keeps `hunt_prey` as its
intent while its execution enters `search_last_seen`: it visits the last
confirmed position and up to four deterministic nearby points before recording
a lost-sight failure.

The headless behavior gate checks both flows and writes a machine-readable report:

```bash
scripts/dev/heavy.sh /Applications/Godot.app/Contents/MacOS/Godot --headless --path . \
  --script res://scripts/dev/p2_behavior_audit.gd -- \
  /private/tmp/animals-p2-behavior.json 2201
```

The visual scene covers a fleeing animal behind a tree, an animal inside a bush,
and predators searching last-seen positions. Run it once per style:

```bash
scripts/dev/heavy.sh /Applications/Godot.app/Contents/MacOS/Godot --path . \
  --script res://scripts/dev/p2_visual_audit.gd -- \
  topdown_kenney /private/tmp/animals-p2-visual 2301

scripts/dev/heavy.sh /Applications/Godot.app/Contents/MacOS/Godot --path . \
  --script res://scripts/dev/p2_visual_audit.gd -- \
  isometric_craftpix /private/tmp/animals-p2-visual 2301
```

## Scenario tuning

`scenario_probe.gd` plays a scenario without a window, using the powers by a fixed rule, and
writes how the player's herd fared (`docs/ARCHITECTURE.md`, Scenarios):

```bash
scripts/dev/heavy.sh /Applications/Godot.app/Contents/MacOS/Godot --headless --path . \
  --script res://scripts/dev/scenario_probe.gd -- \
  long_drought both/0.05/1500 herd -1 120 /private/tmp/drought.json
```

The arguments are the scenario, the rule (`none`, `dig`, `lead`, `both`, with an optional
`/low/far` for when the herd's water counts as running out; against foxes `cull`, `cullhard`,
`away`, `cullaway`, with an optional `/threshold/reach` for how many foxes how near the herd set
it off), the camera (`herd` or `overview`), the seed (-1 for the scenario's own), how many
seconds to watch on after the result, the report, and any `key=value` overrides of the
scenario's bundle.

Three more checks of a scenario, from the real code paths:

- `check_save.gd -- 600 200 lod long_drought` (or `too_many_foxes`) uses the powers the scenario
  offers half way - digs a waterhole by the own herd, culls the fox nearest it, leads it off -
  saves, loads into a second manager, and requires the score, the player's state and every
  pond's level back exactly (populations after a run-on within tolerance)
- `check_autosave.gd -- write scenario`, then `-- resume scenario`, starts «Долгая сушь» (or the
  scenario named after `scenario`, e.g. `-- write scenario too_many_foxes`) from the start page,
  waits for the autosave in a scenario slot, and resumes it with its score and without its
  brief. The write mode deletes every slot, so keep a copy of the player's saves
- `steward_capture.gd -- OUTDIR [style] [quick|brief|full] [scenario]` (windowed, kept on top)
  photographs the brief, play, aiming a waterhole (or, in «Слишком много лис», a cull) and a
  lead, the walk (also as a GIF), the result and the interface at 125 %; its saves go to a
  scratch directory and the player's settings come back as they were

## Current Limitations

- The speeds above x3 are not reached in play. The game steps one tick a frame on the worker
  thread (60 ticks a second at 60 frames, about 3.3 times real time), and a tick of «Долгая сушь»
  takes 16.6 ms on average (p95 23.4) on the reference MacBook Air, the default large map 13.8 ms:
  x4 and x10 both run at about x3.3
- Heredity is four multipliers with fixed costs, not a genome; in sleeping sectors it decides
  only who dies, not how many.
- Terrain and shadow art are placeholders, and the isometric style has no real terrain art. The
  opened and picked carcass stages are drawn by a script, not by an artist.
- There is no shelter logic or authored scenario editor.
- A run replays bit-identically only under the same LOD context. Which agents run full ticks
  follows the camera, and full ticks draw from the shared random stream. The dormant sleep, step
  and wake path draws nothing from it.
- Headless mode runs the same simulation systems, but with LOD enabled it substitutes a fixed
  `headless_active_radius` window at the world center for the camera rect. Everything outside that
  window degrades to coarse tiers and can go dormant, so headless benchmarks measure the LOD path
  rather than full-fidelity simulation. Set `lod.enabled` to `false` in `data/config/debug.json`
  for a full-fidelity run.
