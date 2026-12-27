extends RefCounted

const Helpers := preload("res://scripts/tests/test_helpers.gd")
const PerformanceWindowScript := preload("res://scripts/stats/performance_window.gd")
const ProcessUsage := preload("res://scripts/stats/process_usage.gd")
const LodPresets := preload("res://scripts/server/lod_presets.gd")


func run(a) -> void:
	_test_window_mean_and_max(a)
	_test_process_stat_line(a)
	_test_no_preset_changes_nothing(a)
	_test_min_preset_sets_its_values(a)


func _test_window_mean_and_max(a) -> void:
	var window = PerformanceWindowScript.new()
	for value in [1.0, 2.0, 3.0, 10.0]:
		window.add(value)
	var summary: Dictionary = window.summary()
	a.near(float(summary["mean"]), 4.0, 0.0001, "the window's mean")
	a.near(float(summary["max"]), 10.0, 0.0001, "the window's largest")
	a.near(float(summary["p95"]), 10.0, 0.0001, "the window's p95 as before")
	a.equal(int(summary["count"]), 4, "the window's count as before")
	var empty: Dictionary = PerformanceWindowScript.new().summary()
	a.equal(float(empty["mean"]), 0.0, "an empty window's mean is 0")


func _test_process_stat_line(a) -> void:
	# The name holds a space and brackets; fields 14 and 15 are 250 and 50 ticks.
	var line := "1234 (godot (x)) S 1 2 3 4 5 6 7 8 9 10 250 50 0 0 20 0 1 0"
	a.near(ProcessUsage.cpu_seconds_of(line), 3.0, 0.0001, "CPU seconds are counted after the last bracket")
	a.equal(ProcessUsage.cpu_seconds_of("garbage"), -1.0, "a line with no name gives -1")
	a.near(ProcessUsage.rss_mb_of("VmRSS:\t  204800 kB"), 200.0, 0.0001, "resident memory in MB")


func _test_no_preset_changes_nothing(a) -> void:
	var manager = Helpers.create_manager(31)
	var lod: Dictionary = manager.lod_settings.duplicate(true)
	var navigation: Dictionary = manager.world_state.navigation_config.duplicate(true)
	a.equal(LodPresets.apply(manager, ""), 4, "no preset: the places are written every 4 ticks as now")
	a.equal(LodPresets.apply(manager, "xyz"), 4, "an unknown preset: the same")
	a.is_true(manager.lod_settings == lod, "no preset leaves the LOD settings as they were")
	a.is_true(manager.world_state.navigation_config == navigation, "no preset leaves the route budgets as they were")
	Helpers.destroy_manager(manager)


func _test_min_preset_sets_its_values(a) -> void:
	var manager = Helpers.create_manager(31)
	var preset: Dictionary = LodPresets.PRESETS["min"]
	a.equal(LodPresets.apply(manager, "min"), int(preset["sample_ticks"]), "min tells its own sampling")
	for key in preset["lod"].keys():
		a.equal(manager.lod_settings.get(key), preset["lod"][key], "min sets LOD %s" % key)
	for key in preset["navigation"].keys():
		a.equal(manager.world_state.navigation_config.get(key), preset["navigation"][key], "min sets route %s" % key)
	Helpers.destroy_manager(manager)
