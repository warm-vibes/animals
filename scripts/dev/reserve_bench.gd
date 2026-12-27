extends SceneTree

## What each LOD preset (`LodPresets`) saves of the reserve server's CPU, and what it costs the
## world. Every mode starts from the same seed in a fresh world of `reserve.json` with LOD on and
## the server's awake window, the camera looking as `reserve_soak.gd`'s does on a stream of its own,
## and steps as fast as it can: a warm-up of `WARMUP_SECONDS`, then `minutes` of world time
## measured. A tick here is what the server's is without the files: the world's step, the votes and
## funds (`ReserveSession.tick()`), the camera, and every `sample_ticks` a look at the animals in view.
##
##   godot --headless --path . --script res://scripts/dev/reserve_bench.gd -- [seed=7] [minutes=30]
##       [out=user://reserve_bench.json] [modes=current,current_repeat,optimal,norm,min]
##
## Every `SAMPLE_SECONDS` of world time: each species' count, the events since the last sample, and
## every animal's place by id. The summary sets each mode against `current`: the CPU, the tick in ms,
## how far the counts, the events and the animals' places went from it. `current_repeat` is
## `current` once more: whatever differs between those two is noise (the world may not repeat to the
## step, and modes run one after another in one process), and only what goes beyond it is a loss.
##
## The bench runs flat out, so its CPU share is near 100% in every mode: compare `cpu_ms_per_tick`
## and `realtime_cpu_pct`, the share the server would use at the world's own pace.
##
## Every `SERIES_SECONDS` of world time the tick's mean/p95/max over that stretch goes to the mode's
## `tick_ms_series`, and a line `bench progress <mode> <k>/<n> <minute>/<minutes>` is printed (and
## `... warmup` before the warm-up) for whoever runs the bench (`server/main.py`'s /bench). The exit
## code is 1 when `out` could not be written, 0 otherwise.

const LodPresets := preload("res://scripts/server/lod_presets.gd")
const ProcessUsage := preload("res://scripts/stats/process_usage.gd")
const PerformanceWindowScript := preload("res://scripts/stats/performance_window.gd")
const ServerScript := preload("res://scripts/server/reserve_server.gd")
const SimulationManagerScript := preload("res://scripts/core/simulation_manager.gd")

const SAMPLE_SECONDS := 60.0
const SERIES_SECONDS := 10.0
const LOOK_SECONDS := 25.0
const WARMUP_SECONDS := 120.0
const EVENTS := ["AgentBorn", "AgentDied", "PredationSuccess", "PredationFailed", "HuntStarted"]
const PHASES_KEPT := 10

var manager = null
var session = null
var camera := RandomNumberGenerator.new()
var view_center := Vector2.ZERO
var events: Dictionary = {}
var phase_ms: Dictionary = {}


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	var run_seed := int(args[0]) if args.size() > 0 else 7
	var minutes := float(args[1]) if args.size() > 1 else 30.0
	var output_path := str(args[2]) if args.size() > 2 else "user://reserve_bench.json"
	var modes: Array = Array((str(args[3]) if args.size() > 3 else "current,current_repeat,optimal,norm,min").split(",", false))
	print("reserve bench: seed %d, %.0f min a mode after %.0f s of warm-up, modes %s" % [run_seed, minutes, WARMUP_SECONDS,
		",".join(modes)])
	var runs := {}
	for turn in modes.size():
		runs[modes[turn]] = _run(str(modes[turn]), run_seed, minutes, turn + 1, modes.size())
	var base := "current" if runs.has("current") else str(modes[0])
	var summary := {}
	for mode in modes:
		summary[mode] = _summary(runs[mode], runs[base])
		print(_line(str(mode), summary[mode]))
	var report := {"seed": run_seed, "minutes": minutes, "warmup_seconds": WARMUP_SECONDS, "sample_seconds": SAMPLE_SECONDS,
		"base": base, "noise": summary.get("current_repeat", {}).get("vs_base", {}), "summary": summary, "presets": LodPresets.PRESETS,
		"series": _series(runs, base)}
	var file := FileAccess.open(output_path, FileAccess.WRITE)
	if file == null:
		push_error("cannot write %s" % output_path)
		quit(1)
		return
	file.store_string(JSON.stringify(report, "  "))
	file.close()
	print("written: ", ProjectSettings.globalize_path(output_path))
	quit(0)


## One mode from a fresh world, the `turn`-th of `turns`: its samples and what it cost.
func _run(mode: String, run_seed: int, minutes: float, turn: int, turns: int) -> Dictionary:
	var preset := "" if mode.begins_with("current") else mode
	if preset != "" and not LodPresets.PRESETS.has(preset):
		push_warning("no preset '%s': run as current" % preset)
	var config := ConfigLoader.load_reserve_config()
	var bundle := ConfigLoader.load_reserve_bundle(config)
	manager = SimulationManagerScript.new()
	manager.initialize(bundle, run_seed)
	manager.lod_settings.merge(ServerScript.AWAKE, true)
	var sample_ticks: int = LodPresets.apply(manager, preset)
	manager.set_lod_enabled(true)
	session = ReserveSession.new()
	session.configure(manager, config)
	camera.seed = run_seed * 7919 + 13
	view_center = session.focus_herd().get("center", manager.world_state.bounds.get_center())
	events = {}
	manager.event_bus.event_emitted.connect(_on_event)
	var rate: float = manager.tick_rate
	var look_ticks := maxi(1, int(LOOK_SECONDS * rate))
	var every := maxi(1, int(SAMPLE_SECONDS * rate))
	var total := int(minutes * 60.0 * rate)
	var slice_ticks := maxi(1, int(SERIES_SECONDS * rate))
	var tick := 0
	print("bench progress %s %d/%d warmup" % [mode, turn, turns])
	for _index in int(WARMUP_SECONDS * rate):
		tick += 1
		_tick(tick, look_ticks, sample_ticks)
	events = {}
	phase_ms = {}
	var times = PerformanceWindowScript.new()
	times.capacity = maxi(1, total)
	var slice = PerformanceWindowScript.new()
	slice.capacity = slice_ticks
	var tick_series: Array = []
	var samples: Array = [_sample(0.0)]
	var wall_from := Time.get_ticks_msec()
	var cpu_from := ProcessUsage.cpu_seconds()
	for index in range(1, total + 1):
		tick += 1
		var begun := Time.get_ticks_usec()
		_tick(tick, look_ticks, sample_ticks)
		var spent := float(Time.get_ticks_usec() - begun) / 1000.0
		times.add(spent)
		slice.add(spent)
		if index % slice_ticks == 0:
			var part: Dictionary = slice.summary()
			var minute := float(index) / rate / 60.0
			tick_series.append({"minute": snappedf(minute, 0.001), "mean": snappedf(float(part["mean"]), 0.001),
				"p95": snappedf(float(part["p95"]), 0.001), "max": snappedf(float(part["max"]), 0.001)})
			slice = PerformanceWindowScript.new()
			slice.capacity = slice_ticks
			print("bench progress %s %d/%d %.2f/%.2f" % [mode, turn, turns, minute, minutes])
		var counters: Dictionary = manager.world_state.performance_counters
		for key in counters.keys():
			if str(key).ends_with("_ms"):
				phase_ms[key] = float(phase_ms.get(key, 0.0)) + float(counters[key])
		if index % every == 0:
			samples.append(_sample(float(index) / rate / 60.0))
	var cpu := ProcessUsage.cpu_seconds()
	var wall := float(Time.get_ticks_msec() - wall_from) / 1000.0
	var phases: Array = []
	for key in phase_ms.keys():
		phases.append([str(key), float(phase_ms[key]) / float(maxi(1, total))])
	phases.sort_custom(func(x: Array, y: Array) -> bool: return float(x[1]) > float(y[1]))
	var result := {"mode": mode, "preset": preset, "sample_ticks": sample_ticks, "ticks": total, "wall_seconds": wall,
		"cpu_seconds": cpu - cpu_from if cpu >= 0.0 and cpu_from >= 0.0 else -1.0, "tick_ms": times.summary(),
		"rss_mb": ProcessUsage.rss_mb(), "simulated_seconds": float(total) / rate, "samples": samples,
		"phases_ms_per_tick": phases.slice(0, PHASES_KEPT), "tick_series": tick_series}
	manager.event_bus.event_emitted.disconnect(_on_event)
	session = null
	manager.shutdown()
	manager.free()
	manager = null
	return result


## One tick as the server steps it, without the files.
func _tick(tick: int, look_ticks: int, sample_ticks: int) -> void:
	manager.step_once()
	session.tick()
	if tick % look_ticks == 0:
		_look(tick / look_ticks)
	var half: Vector2 = ServerScript.HALF_VIEW
	manager.set_lod_view(Rect2(view_center - half, half * 2.0), view_center, false)
	if tick % sample_ticks == 0:
		_in_view()


## Where the camera looks, as `reserve_soak.gd`'s: by turns a living ward and the focus herd.
func _look(turn: int) -> void:
	var world = manager.world_state
	var at = null
	if turn % 2 == 0:
		var wards: Array = []
		for id in world.adoptions.keys():
			if float(world.adoptions[id].get("died_at", -1.0)) < 0.0:
				wards.append(int(id))
		wards.sort()
		if not wards.is_empty():
			var agent = world.get_agent(wards[camera.randi_range(0, wards.size() - 1)])
			if agent != null and agent.is_alive:
				at = agent.position
	if at == null:
		at = session.focus_herd().get("center", world.bounds.get_center())
	view_center = at


## What the server's `_look()` reads: the animals in view, awake and asleep.
func _in_view() -> int:
	var half: Vector2 = ServerScript.HALF_VIEW
	var about := Rect2(view_center - half, half * 2.0)
	var found: Array = []
	var world = manager.world_state
	for agent in world.get_living_agents():
		if agent != null and agent.is_alive and about.has_point(agent.position):
			found.append_array([agent.id, roundi(agent.position.x), roundi(agent.position.y)])
	for sector in world._sector_states.values():
		for record in sector.get("dormant_records", []):
			var at := Vector2(record.get("position", Vector2.ZERO))
			if about.has_point(at):
				found.append_array([int(record.get("id", -1)), roundi(at.x), roundi(at.y)])
	return found.size()


func _on_event(event: Dictionary) -> void:
	var kind := str(event.get("type", ""))
	if not EVENTS.has(kind):
		return
	events[kind] = int(events.get(kind, 0)) + 1
	if kind == "AgentDied":
		var key := "AgentDied:%s" % str(event.get("data", {}).get("cause", "other"))
		events[key] = int(events.get(key, 0)) + 1


## The world at `minute`: counts, the events since the last sample, and every animal's place.
func _sample(minute: float) -> Dictionary:
	var world = manager.world_state
	var places := {}
	var active := 0
	for agent in world.get_living_agents():
		if agent != null and agent.is_alive:
			places[int(agent.id)] = agent.position
			active += 1
	for sector in world._sector_states.values():
		for record in sector.get("dormant_records", []):
			places[int(record.get("id", -1))] = Vector2(record.get("position", Vector2.ZERO))
	var sample := {"minute": minute, "counts": session.census(), "events": events.duplicate(), "active": active,
		"dormant": places.size() - active, "places": places}
	events = {}
	return sample


## A mode against the base: what it cost and how far it went.
func _summary(run: Dictionary, base: Dictionary) -> Dictionary:
	var cpu := float(run["cpu_seconds"])
	var times: Dictionary = run["tick_ms"]
	var result := {"preset": run["preset"], "sample_ticks": run["sample_ticks"], "ticks": run["ticks"],
		"wall_seconds": snappedf(float(run["wall_seconds"]), 0.01), "cpu_seconds": snappedf(cpu, 0.01),
		"cpu_pct": snappedf(cpu * 100.0 / maxf(0.001, float(run["wall_seconds"])), 0.1) if cpu >= 0.0 else -1.0,
		"cpu_ms_per_tick": snappedf(cpu * 1000.0 / float(maxi(1, int(run["ticks"]))), 0.001) if cpu >= 0.0 else -1.0,
		"realtime_cpu_pct": snappedf(cpu * 100.0 / maxf(0.001, float(run["simulated_seconds"])), 0.1) if cpu >= 0.0 else -1.0,
		"tick_ms": {"mean": snappedf(float(times["mean"]), 0.001), "p95": snappedf(float(times["p95"]), 0.001),
			"max": snappedf(float(times["max"]), 0.001)}, "tick_ms_series": run["tick_series"],
		"rss_mb": snappedf(float(run["rss_mb"]), 0.1), "events": _totals(run),
		"final_counts": run["samples"][run["samples"].size() - 1]["counts"], "phases_ms_per_tick": run["phases_ms_per_tick"]}
	var base_cpu := float(base["cpu_seconds"])
	var errors := _errors(run, base)
	errors["cpu_change_pct"] = snappedf((cpu - base_cpu) * 100.0 / base_cpu, 0.1) if cpu >= 0.0 and base_cpu > 0.0 else 0.0
	errors["tick_mean_change_pct"] = snappedf((float(times["mean"]) - float(base["tick_ms"]["mean"])) * 100.0
		/ maxf(0.000001, float(base["tick_ms"]["mean"])), 0.1)
	result["vs_base"] = errors
	return result


## The events of a whole run, by kind.
func _totals(run: Dictionary) -> Dictionary:
	var totals := {}
	for sample in run["samples"]:
		for kind in sample["events"].keys():
			totals[kind] = int(totals.get(kind, 0)) + int(sample["events"][kind])
	return totals


## How far a run went from the base: each species' count (the mean of |difference| / base count over
## the samples, and at the end), each kind of event over the whole run, and the animals' places
## (the mean distance between the same animal in both, and the share of the base's animals the run
## no longer has).
func _errors(run: Dictionary, base: Dictionary) -> Dictionary:
	var samples: Array = run["samples"]
	var base_samples: Array = base["samples"]
	var count := mini(samples.size(), base_samples.size())
	var species_error := {}
	var places_error: Array = []
	for index in count:
		var counts: Dictionary = samples[index]["counts"]
		var base_counts: Dictionary = base_samples[index]["counts"]
		for species in base_counts.keys():
			species_error[species] = float(species_error.get(species, 0.0)) + absf(float(counts.get(species, 0))
				- float(base_counts[species])) / maxf(1.0, float(base_counts[species]))
		places_error.append(_places_error(samples[index]["places"], base_samples[index]["places"]))
	var counts_error := {}
	var mean_count_error := 0.0
	for species in species_error.keys():
		counts_error[species] = snappedf(float(species_error[species]) / float(maxi(1, count)), 0.0001)
		mean_count_error += float(counts_error[species])
	var final_error := {}
	if count > 0:
		var last: Dictionary = samples[count - 1]["counts"]
		var base_last: Dictionary = base_samples[count - 1]["counts"]
		for species in base_last.keys():
			final_error[species] = int(last.get(species, 0)) - int(base_last[species])
	var totals := _totals(run)
	var base_totals := _totals(base)
	var events_error := {}
	for kind in base_totals.keys():
		events_error[kind] = snappedf(absf(float(totals.get(kind, 0)) - float(base_totals[kind])) / maxf(1.0, float(base_totals[kind])), 0.0001)
	var distance := 0.0
	var missing := 0.0
	for entry in places_error:
		distance += float(entry["mean_distance"])
		missing += float(entry["missing_share"])
	return {"counts_relative_error": counts_error,
		"counts_relative_error_mean": snappedf(mean_count_error / maxf(1.0, float(counts_error.size())), 0.0001),
		"final_count_difference": final_error, "events_relative_error": events_error,
		"position_mean_distance": snappedf(distance / maxf(1.0, float(places_error.size())), 0.01),
		"position_final_distance": places_error[places_error.size() - 1]["mean_distance"] if not places_error.is_empty() else 0.0,
		"missing_share_mean": snappedf(missing / maxf(1.0, float(places_error.size())), 0.0001)}


func _places_error(places: Dictionary, base_places: Dictionary) -> Dictionary:
	var total := 0.0
	var shared := 0
	for id in base_places.keys():
		if places.has(id):
			total += Vector2(places[id]).distance_to(Vector2(base_places[id]))
			shared += 1
	return {"mean_distance": snappedf(total / float(maxi(1, shared)), 0.01),
		"missing_share": snappedf(1.0 - float(shared) / float(maxi(1, base_places.size())), 0.0001)}


## Over time, every mode: the counts, the events, awake and asleep, and the places against the base.
func _series(runs: Dictionary, base: String) -> Dictionary:
	var series := {}
	for mode in runs.keys():
		var rows: Array = []
		var base_samples: Array = runs[base]["samples"]
		for index in runs[mode]["samples"].size():
			var sample: Dictionary = runs[mode]["samples"][index]
			var row := {"minute": sample["minute"], "counts": sample["counts"], "events": sample["events"],
				"active": sample["active"], "dormant": sample["dormant"]}
			if index < base_samples.size():
				row["vs_base"] = _places_error(sample["places"], base_samples[index]["places"])
			rows.append(row)
		series[mode] = rows
	return series


func _line(mode: String, summary: Dictionary) -> String:
	var against: Dictionary = summary["vs_base"]
	return "%-15s cpu %.2f ms/tick (%.1f%% at real time, %+.1f%%) | tick %.2f / p95 %.2f / max %.2f ms | %.0f MB | counts off %.1f%% | places off %.0f, gone %.1f%%" % [
		mode, float(summary["cpu_ms_per_tick"]), float(summary["realtime_cpu_pct"]), float(against["cpu_change_pct"]),
		float(summary["tick_ms"]["mean"]), float(summary["tick_ms"]["p95"]), float(summary["tick_ms"]["max"]), float(summary["rss_mb"]),
		float(against["counts_relative_error_mean"]) * 100.0, float(against["position_mean_distance"]),
		float(against["missing_share_mean"]) * 100.0]
