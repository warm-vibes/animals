extends RefCounted

## How much of the reserve's world is stepped in full, as three presets the server may run with
## (`RESERVE_LOD_PRESET` in its environment, else `lod_preset` in `reserve.json`). None chosen, the
## world lives as it always has. Each is made of settings the world already has:
##
## - `lod`: the simulation manager's `lod_settings` - how far past the view animals stay fully
##   awake (`near_margin`) and half awake (`mid_margin`), how often the half-awake and the far ones
##   are stepped in full and choose what to do, how often a sleeping sector moves on;
## - `navigation`: the world's `navigation_config` - how many routes may be searched a tick, how
##   many of them new, how many short local ones;
## - `sample_ticks`: how often the server writes where the animals about the camera are.
##
## `optimal` gives up least, `min` saves most. How far an animal sees is not touched by any.

const DEFAULT_SAMPLE_TICKS := 4

const PRESETS := {
	"optimal": {
		"lod": {"near_margin": 60.0, "mid_margin": 240.0, "mid_update_interval_ticks": 6, "far_update_interval_ticks": 8,
			"mid_decision_interval_ticks": 4, "far_decision_interval_ticks": 10, "very_far_sector_step_seconds": 1.0},
		"navigation": {"path_budget_per_tick": 48, "max_new_paths_per_tick": 14, "local_path_budget_per_tick": 5},
		"sample_ticks": 4,
	},
	"norm": {
		"lod": {"near_margin": 40.0, "mid_margin": 180.0, "mid_update_interval_ticks": 8, "far_update_interval_ticks": 12,
			"mid_decision_interval_ticks": 5, "far_decision_interval_ticks": 14, "very_far_sector_step_seconds": 1.5},
		"navigation": {"path_budget_per_tick": 32, "max_new_paths_per_tick": 10, "local_path_budget_per_tick": 4},
		"sample_ticks": 6,
	},
	"min": {
		"lod": {"near_margin": 20.0, "mid_margin": 120.0, "mid_update_interval_ticks": 10, "far_update_interval_ticks": 16,
			"mid_decision_interval_ticks": 6, "far_decision_interval_ticks": 20, "very_far_sector_step_seconds": 2.0},
		"navigation": {"path_budget_per_tick": 20, "max_new_paths_per_tick": 6, "local_path_budget_per_tick": 3},
		"sample_ticks": 9,
	},
}


## Puts the preset `preset_name` on `manager` and its world, and returns how many ticks apart the
## animals' places are to be written. An empty or unknown name changes nothing.
static func apply(manager, preset_name: String) -> int:
	if not PRESETS.has(preset_name):
		return DEFAULT_SAMPLE_TICKS
	var preset: Dictionary = PRESETS[preset_name]
	manager.lod_settings.merge(preset["lod"], true)
	if manager.world_state != null:
		manager.world_state.navigation_config.merge(preset["navigation"], true)
	return int(preset["sample_ticks"])
