extends SceneTree

## The living reserve as a stream that no one draws here: the world stepped headless, its camera
## directing itself, and what is in view written as small files every viewer's own device draws
## (`web/`). The server pays for one world however many watch, and the files can be cached by
## anything between it and them.
##
##   godot --headless --path . --script res://scripts/server/reserve_server.gd -- <out folder>
##
## In `<out>/live/`: `<seq>.json`, a chunk of `CHUNK_TICKS` ticks, never changed once written - the
## camera and the animals about it a few times a second, their names, the bodies, the sky and what
## was told; the viewer glides between the looks. In `<out>/status.json`, every second: the counts,
## the vote, the funds, the paid orders waiting and settled, and what the server costs (`perf`). With
## `RESERVE_LOD_PRESET` (or `lod_preset` in `reserve.json`) set to a preset of `LodPresets`, fewer of
## the animals out of view are stepped in full; unset, the world lives as it always has. Chat lines and paid orders come in on
## the local port (`ViewerLink`). The world goes on from its newest save.
##
## The clock is the world's: a server too slow for full speed gives a slower world, not a broken one.

const SAMPLE_TICKS := 4
const CHUNK_TICKS := 36
const CHUNKS_KEPT := 90
## Half of what is kept awake about the camera, in world units: a phone's tall view and some more.
const HALF_VIEW := Vector2(800.0, 850.0)
## How far past the view animals stay fully awake, and half awake: no one here can turn the camera,
## so the game's wide rings (a sector and more) would step a hundred animals no viewer sees.
const AWAKE := {"near_margin": 60.0, "mid_margin": 300.0, "mid_update_interval_ticks": 6}
const SPECIES := ["herbivore", "predator", "wolf", "hare", "scavenger"]
const EATING := [&"graze", &"scavenge_carcass", &"drink"]
const HURRYING := [&"flee_to_safe_area", &"hunt_prey"]
const LodPresets := preload("res://scripts/server/lod_presets.gd")
const ProcessUsage := preload("res://scripts/stats/process_usage.gd")
## How often the CPU share in `status.json` is taken anew, in ms; and how many of the tick's
## costliest parts it names.
const CPU_EVERY_MS := 15000
const PHASES_SHOWN := 5


## Stands where the game's camera does, for the director: where it looks and how near.
class View:
	var center := Vector2.ZERO
	var zoom := 1.0
	var bounds := Rect2()

	func set_view(at: Vector2, factor: float) -> void:
		zoom = factor
		center = at.clamp(bounds.position + Vector2(360.0, 360.0), bounds.end - Vector2(360.0, 360.0))

	func move_to_world_position(at: Vector2, _clear_focus: bool = true) -> void:
		set_view(at, zoom)

	func view_center() -> Vector2:
		return center

	func zoom_factor() -> float:
		return zoom

	func view_span() -> float:
		return HALF_VIEW.x * 1.6 / zoom

	func zoom_to_fit(rect: Rect2) -> float:
		return clampf(HALF_VIEW.x * 1.6 / maxf(1.0, maxf(rect.size.x, rect.size.y)), 0.22, 1.0)


var out := ""
var manager = null
var session = null
var story = preload("res://scripts/story/story_book.gd").new()
var director = null
var view := View.new()
var link := ViewerLink.new()
var selection: Dictionary = {}
var config: Dictionary = {}
var _seq := 0
## The first chunk this run writes: older ones went with the run before.
var _first := 0
var _behind := 0.0
var _autosave_ticks := 2160
var _looks: Array = []
var _who: Dictionary = {}
var _said: Array = []
var _told: Array = []
var _chunk_from := 0.0
var _status_at := 0
var _step_ms := 0.0
var _speed_from := [0, 0.0]
var _speed := 1.0
## Ticks apart the animals' places are written (`LodPresets`), and the preset the world runs with.
var _sample_ticks := SAMPLE_TICKS
var _preset := ""
## The whole tick, from the world's step to the files written, for `status.json`'s `perf`.
var _tick_times = preload("res://scripts/stats/performance_window.gd").new()
var _cpu_from := [0, 0.0]
var _cpu_pct := -1.0
## What each part of the tick cost since the CPU was last taken, in ms summed, and over how many
## ticks; the costliest of them as last counted.
var _phase_ms: Dictionary = {}
var _phase_ticks := 0
var _phases: Array = []


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	out = str(args[0]) if args.size() > 0 else "user://stream"
	DirAccess.make_dir_recursive_absolute(out.path_join("live"))
	for file in DirAccess.get_files_at(out.path_join("live")):
		DirAccess.remove_absolute(out.path_join("live").path_join(file))
	config = ConfigLoader.load_reserve_config()
	manager = preload("res://scripts/core/simulation_manager.gd").new()
	var path := SaveSystem.latest_slot(SaveSystem.KIND_RESERVE)
	var data := SaveSystem.read(path) if path != "" else {}
	if data.has("config_bundle"):
		data["config_bundle"] = ConfigLoader.with_reserve_powers(data["config_bundle"], config)
	if not data.is_empty() and SaveSystem.restore(manager, data):
		selection = data.get("selection", {})
	else:
		data = {}
		var bundle := ConfigLoader.load_reserve_bundle(config)
		selection = bundle["reserve"]["selection"]
		var seed_value := int(config.get("seed", 0))
		manager.initialize(bundle, seed_value if seed_value != 0 else 1 + int(Time.get_unix_time_from_system()) % 999983)
	manager.lod_settings.merge(AWAKE, true)
	var asked := OS.get_environment("RESERVE_LOD_PRESET")
	if asked == "":
		asked = str(config.get("lod_preset", ""))
	_sample_ticks = LodPresets.apply(manager, asked)
	if LodPresets.PRESETS.has(asked):
		_preset = asked
	elif asked != "":
		push_warning("no LOD preset '%s': the world runs as it always has" % asked)
	manager.set_lod_enabled(true)
	story.bind(manager)
	story.begin(data.get("story", {}))
	story.lineage.capacity = int(config.get("story_animals", story.lineage.capacity))
	session = ReserveSession.new()
	session.story = story
	session.import_state(data.get("reserve", {}))
	session.configure(manager, config)
	session.told.connect(_on_told)
	view.bounds = manager.world_state.bounds
	view.set_view(session.focus_herd().get("center", view.bounds.get_center()), 1.0)
	director = ReserveDirector.new()
	director.configure(manager, view, session, config)
	director.story = story
	director.clock = func() -> int: return int(manager.simulation_time * 1000.0)
	director.caption_changed.connect(func(text: String, seconds: float) -> void: _said.append(["cap", _at(), text, seconds]))
	if not link.listen(config):
		push_error("the reserve's local port is taken: no viewers' lines will come in")
	_autosave_ticks = maxi(1, int(float(config.get("autosave_seconds", 120.0)) * manager.tick_rate))
	# Chunk numbers grow over restarts too, so a cache never answers with an older world's.
	_seq = int(Time.get_unix_time_from_system() / 2.0)
	_first = _seq + 1
	_chunk_from = manager.simulation_time
	_speed_from = [Time.get_ticks_msec(), manager.simulation_time]
	_cpu_from = [Time.get_ticks_msec(), ProcessUsage.cpu_seconds()]
	_write("world.json", {"bounds": [view.bounds.size.x, view.bounds.size.y], "seed": manager.seed, "species": SPECIES,
		"tick": manager.tick_duration})
	_save()   # the map is drawn from a save: there is one from the start
	Engine.max_fps = 40
	print("reserve server: seed %d, %s, lod preset %s" % [manager.seed, "a saved world" if not data.is_empty() else "a new world",
		_preset if _preset != "" else "none"])


func _process(delta: float) -> bool:
	_behind = minf(_behind + delta, manager.tick_duration * 3.0)
	if _behind < manager.tick_duration:
		return false
	_behind -= manager.tick_duration
	for message in link.poll():
		session.hear(message)
	var begun := Time.get_ticks_usec()
	manager.step_once()
	var stepped := Time.get_ticks_usec()
	_count_world_phases()
	session.tick()
	story.tick(manager.simulation_time)
	director.update()
	_follow()
	var part := Time.get_ticks_usec()
	_add_phase("server_world_step_ms", stepped - begun)
	_add_phase("server_session_story_director_ms", part - stepped)
	_step_ms = lerpf(_step_ms, float(part - begun) / 1000.0, 0.02)
	var tick: int = manager.current_tick
	if tick % _sample_ticks == 0:
		_look()
		part = _add_phase("server_look_ms", Time.get_ticks_usec() - part)
	if tick % CHUNK_TICKS == 0:
		_write_chunk()
		part = _add_phase("server_chunk_ms", Time.get_ticks_usec() - part)
	if Time.get_ticks_msec() - _status_at >= 1000:
		_status_at = Time.get_ticks_msec()
		_write_status()
		part = _add_phase("server_status_ms", Time.get_ticks_usec() - part)
	if tick % _autosave_ticks == 0:
		_save()
		part = _add_phase("server_save_ms", Time.get_ticks_usec() - part)
	_phase_ticks += 1
	_tick_times.add(float(Time.get_ticks_usec() - begun) / 1000.0)
	return false


## The world's own costs of the tick just stepped (`WorldState.performance_counters`, the `_ms` ones).
func _count_world_phases() -> void:
	var counters: Dictionary = manager.world_state.performance_counters
	for key in counters.keys():
		if str(key).ends_with("_ms"):
			_phase_ms[key] = float(_phase_ms.get(key, 0.0)) + float(counters[key])


## Adds `usec` to a part of the tick; returns now, where the next part starts.
func _add_phase(name: String, usec: int) -> int:
	_phase_ms[name] = float(_phase_ms.get(name, 0.0)) + float(usec) / 1000.0
	return Time.get_ticks_usec()


## The camera on what the director follows, and the world awake about it once it has landed.
func _follow() -> void:
	if director.is_moving():
		return
	var agent = manager.world_state.get_agent(director.current_id)
	if agent != null and agent.is_alive:
		view.set_view(view.center.lerp(agent.position, 0.06), view.zoom)
	manager.set_lod_view(Rect2(view.center - HALF_VIEW, HALF_VIEW * 2.0), view.center, false)


## One look at what is about the camera: `[seconds into the chunk, x, y, zoom, [id, x, y, doing, ...]]`,
## doing 1 eating or drinking, 2 in a hurry, 0 anything else; asleep animals stand.
func _look() -> void:
	var half := HALF_VIEW / view.zoom
	var about := Rect2(view.center - half, half * 2.0)
	var animals := []
	var world = manager.world_state
	for agent in world.get_living_agents():
		if agent == null or not agent.is_alive or not about.has_point(agent.position):
			continue
		var doing := 0
		if agent.current_action in EATING:
			doing = 1
		elif agent.ai_state == &"panic" or agent.current_action in HURRYING:
			doing = 2
		animals.append_array([agent.id, roundi(agent.position.x), roundi(agent.position.y), doing])
		if not _who.has(agent.id):
			_who[agent.id] = _card(agent, world)
	for sector in world._sector_states.values():
		for record in sector.get("dormant_records", []):
			var at := Vector2(record.get("position", Vector2.ZERO))
			if not about.has_point(at):
				continue
			var id := int(record.get("id", -1))
			animals.append_array([id, roundi(at.x), roundi(at.y), 0])
			if not _who.has(id):
				_who[id] = [SPECIES.find(str(record.get("species_type", ""))), 100, story.name_of_id(id), ""]
	_looks.append([snappedf(_at(), 0.01), roundi(view.center.x), roundi(view.center.y), snappedf(view.zoom, 0.001), animals])


## An animal as the viewer draws it: `[species, size in hundredths, name, who cares for it]`.
func _card(agent, world) -> Array:
	var size := pow(maxf(0.1, float(agent.trait_size)), 1.0 / 3.0)
	size *= {"young": 0.72, "old": 1.08}.get(str(agent.get_age_stage()), 1.0) if agent.has_method("get_age_stage") else 1.0
	return [SPECIES.find(agent.species_type), roundi(size * 100.0), story.name_of(agent),
		str(world.adoptions.get(agent.id, {}).get("viewer_name", ""))]


func _at() -> float:
	return manager.simulation_time - _chunk_from


func _on_told(line: Dictionary) -> void:
	_said.append(["told", _at(), str(line["text"]), str(line["kind"])])
	_told.append({"text": str(line["text"]), "kind": str(line["kind"]), "at": int(Time.get_unix_time_from_system())})
	_told = _told.slice(-12)


func _write_chunk() -> void:
	var world = manager.world_state
	var half := HALF_VIEW * 1.3
	var about := Rect2(view.center - half, half * 2.0)
	var bodies := []
	for id in world.carcasses.keys():
		var body: Dictionary = world.carcasses[id]
		var at := Vector2(body.get("position", Vector2.ZERO))
		if about.has_point(at):
			var left := clampf(float(body.get("meat_remaining", 0.0)) / maxf(0.001, float(body.get("meat_total", 1.0))), 0.0, 1.0)
			bodies.append_array([roundi(at.x), roundi(at.y), SPECIES.find(str(body.get("source_species", ""))),
				clampi(int((1.0 - left) * 3.0), 0, 2)])
	_seq += 1
	_write("live/%d.json" % _seq, {"n": _seq, "long": snappedf(_at(), 0.001), "looks": _looks, "who": _who, "bodies": bodies,
		"sky": _sky(), "said": _said, "follow": director.current_id})
	DirAccess.remove_absolute(out.path_join("live/%d.json" % (_seq - CHUNKS_KEPT)))
	_looks = []
	_who = {}
	_said = []
	_chunk_from = manager.simulation_time


## The season, the hour and the weather as the viewer tints and strews them.
func _sky() -> Dictionary:
	var world = manager.world_state
	var climate: Dictionary = manager.config_bundle.get("world", {}).get("climate", {})
	var clock: Dictionary = Climate.evaluate(climate, manager.simulation_time)
	var light: Color = clock.get("light_color", Color.WHITE)
	var sky := {"season": str(world.climate.season_id), "year": int(world.climate.year) + 1,
		"light": [snappedf(light.r, 0.01), snappedf(light.g, 0.01), snappedf(light.b, 0.01)]}
	if world.weather_on:
		var shown: Dictionary = Weather.visual(world.weather_config, str(clock.get("season_id", "spring")), manager.simulation_time,
			world.trait_world, world.weather_forced())
		for part in ["rain", "snow", "fog", "heat"]:
			sky[part] = snappedf(float(shown.get(part, 0.0)), 0.01)
	return sky


func _write_status() -> void:
	var now: float = session.now()
	var wall := Time.get_ticks_msec()
	if wall - int(_speed_from[0]) > 15000:
		_speed = (manager.simulation_time - float(_speed_from[1])) * 1000.0 / float(wall - int(_speed_from[0]))
		_speed_from = [wall, manager.simulation_time]
	if wall - int(_cpu_from[0]) > CPU_EVERY_MS:
		_take_cpu(wall)
	var vote := {"next": maxf(0.0, session.vote.next_at - now)}
	if not session.vote.current.is_empty():
		var tallies: Array = session.vote.tallies()
		vote = {"left": maxf(0.0, float(session.vote.current["closes_at"]) - now), "choices": range(tallies.size()).map(
			func(index: int) -> Array: return [str(session.vote.current["choices"][index].get("label", "")), int(tallies[index])])}
	var cooling := {}
	var menu: Dictionary = config.get("donations", {}).get("menu", {})
	for power in menu.keys():
		cooling[power] = maxf(0.0, float(manager.world_state.player.budget.get(power, {}).get("cooldown_until", 0.0)) - now)
	_write("status.json", {"at": Time.get_unix_time_from_system(), "seq": _seq, "first": _first, "speed": snappedf(_speed, 0.01),
		"step_ms": snappedf(_step_ms, 0.1), "counts": session.census(), "lost": session.lost, "sky": _sky(), "vote": vote,
		"teams": session.book.active_teams(maxf(0.0, session._teams_counted_at)), "cooling": cooling, "menu": menu,
		"waiting": session.donations.waiting, "done": session.donations.done.slice(-60), "told": _told, "perf": _perf()})


## What the server costs: the whole tick in ms over the last 1800 ticks, the CPU share over the
## last `CPU_EVERY_MS` (-1 off Linux), the memory resident, the animals stepped and asleep, the
## preset, and the parts of the tick that cost most, in ms a tick.
func _perf() -> Dictionary:
	var times: Dictionary = _tick_times.summary()
	var dormant := 0
	for sector in manager.world_state._sector_states.values():
		dormant += sector.get("dormant_records", []).size()
	return {"tick_ms": {"mean": snappedf(float(times["mean"]), 0.01), "p95": snappedf(float(times["p95"]), 0.01),
		"max": snappedf(float(times["max"]), 0.01)}, "cpu_pct": snappedf(_cpu_pct, 0.1),
		"rss_mb": snappedf(ProcessUsage.rss_mb(), 0.1), "active": manager.world_state.get_living_agents().size(),
		"dormant": dormant, "preset": _preset if _preset != "" else "none", "phases": _phases}


## The CPU share since it was last taken, and the costliest parts of the ticks between.
func _take_cpu(wall: int) -> void:
	var cpu := ProcessUsage.cpu_seconds()
	if cpu >= 0.0 and float(_cpu_from[1]) >= 0.0:
		_cpu_pct = (cpu - float(_cpu_from[1])) * 100000.0 / float(maxi(1, wall - int(_cpu_from[0])))
	_cpu_from = [wall, cpu]
	var parts: Array = []
	for key in _phase_ms.keys():
		parts.append([str(key), float(_phase_ms[key]) / float(maxi(1, _phase_ticks))])
	parts.sort_custom(func(x: Array, y: Array) -> bool: return float(x[1]) > float(y[1]))
	_phases = parts.slice(0, PHASES_SHOWN).map(func(x: Array) -> Array: return [x[0], snappedf(float(x[1]), 0.001)])
	_phase_ms.clear()
	_phase_ticks = 0


func _save() -> void:
	SaveSystem.save(manager, selection, "", story.export_state(), session.export_state())


## Written aside and moved into place, so no one reads half a file.
func _write(name: String, data: Dictionary) -> void:
	var path := out.path_join(name)
	var file := FileAccess.open(path + ".part", FileAccess.WRITE)
	if file == null:
		push_error("cannot write %s" % path)
		return
	file.store_string(JSON.stringify(data))
	file.close()
	DirAccess.rename_absolute(path + ".part", path)
