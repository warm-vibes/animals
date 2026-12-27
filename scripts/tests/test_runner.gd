extends Node

const TestAssertScript := preload("res://scripts/tests/test_assert.gd")

const SUITES := [
	{"name": "P0PerformanceTests", "script": preload("res://scripts/tests/p0_performance_tests.gd")},
	{"name": "P1ObstacleDepthTests", "script": preload("res://scripts/tests/p1_obstacle_depth_tests.gd")},
	{"name": "P2BehaviorTests", "script": preload("res://scripts/tests/p2_behavior_tests.gd")},
	{"name": "P3BalanceTests", "script": preload("res://scripts/tests/p3_balance_tests.gd")},
	{"name": "MovementEcologyTests", "script": preload("res://scripts/tests/movement_ecology_tests.gd")},
	{"name": "EvaluatorTests", "script": preload("res://scripts/tests/evaluator_tests.gd")},
	{"name": "SelectorTests", "script": preload("res://scripts/tests/selector_tests.gd")},
	{"name": "StateTests", "script": preload("res://scripts/tests/state_tests.gd")},
	{"name": "ClimateTests", "script": preload("res://scripts/tests/climate_tests.gd")},
	{"name": "SimulationTests", "script": preload("res://scripts/tests/simulation_tests.gd")},
	{"name": "DormantPositionTests", "script": preload("res://scripts/tests/dormant_position_tests.gd")},
	{"name": "FoodAndFearTests", "script": preload("res://scripts/tests/food_and_fear_tests.gd")},
	{"name": "GroundTracesTests", "script": preload("res://scripts/tests/ground_traces_tests.gd")},
	{"name": "ViewEffectsTests", "script": preload("res://scripts/tests/view_effects_tests.gd")},
	{"name": "HudReadoutTests", "script": preload("res://scripts/tests/hud_readout_tests.gd")},
	{"name": "StoryTests", "script": preload("res://scripts/tests/story_tests.gd")},
	{"name": "ChronicleTests", "script": preload("res://scripts/tests/chronicle_tests.gd")},
	{"name": "ViewToolsTests", "script": preload("res://scripts/tests/view_tools_tests.gd")},
	{"name": "PhotoModeTests", "script": preload("res://scripts/tests/photo_mode_tests.gd")},
	{"name": "TraitsTests", "script": preload("res://scripts/tests/traits_tests.gd")},
	{"name": "BreedingTests", "script": preload("res://scripts/tests/breeding_tests.gd")},
	{"name": "WaterTests", "script": preload("res://scripts/tests/water_tests.gd")},
	{"name": "SeasonTests", "script": preload("res://scripts/tests/season_tests.gd")},
	{"name": "ReachTests", "script": preload("res://scripts/tests/reach_tests.gd")},
	{"name": "HuntReachTests", "script": preload("res://scripts/tests/hunt_reach_tests.gd")},
	{"name": "HerdMigrationTests", "script": preload("res://scripts/tests/herd_migration_tests.gd")},
	{"name": "PreySwitchingTests", "script": preload("res://scripts/tests/prey_switching_tests.gd")},
	{"name": "PlayerCommandTests", "script": preload("res://scripts/tests/player_command_tests.gd")},
	{"name": "WaterholeTests", "script": preload("res://scripts/tests/waterhole_tests.gd")},
	{"name": "LeadHerdTests", "script": preload("res://scripts/tests/lead_herd_tests.gd")},
	{"name": "ScenarioTests", "script": preload("res://scripts/tests/scenario_tests.gd")},
	{"name": "StewardUiTests", "script": preload("res://scripts/tests/steward_ui_tests.gd")},
	{"name": "CullTests", "script": preload("res://scripts/tests/cull_tests.gd")},
	{"name": "HerdFlightTests", "script": preload("res://scripts/tests/herd_flight_tests.gd")},
	{"name": "PairHuntingTests", "script": preload("res://scripts/tests/pair_hunting_tests.gd")},
	{"name": "BiomeFieldTests", "script": preload("res://scripts/tests/biome_field_tests.gd")},
	{"name": "TerritoryTests", "script": preload("res://scripts/tests/territory_tests.gd")},
	{"name": "SeasonalPastureTests", "script": preload("res://scripts/tests/seasonal_pasture_tests.gd")},
	{"name": "WolfPackTests", "script": preload("res://scripts/tests/wolf_pack_tests.gd")},
	{"name": "ReserveCommandTests", "script": preload("res://scripts/tests/reserve_command_tests.gd")},
	{"name": "ReserveSessionTests", "script": preload("res://scripts/tests/reserve_session_tests.gd")},
	{"name": "WeatherTests", "script": preload("res://scripts/tests/weather_tests.gd")},
	{"name": "HareTests", "script": preload("res://scripts/tests/hare_tests.gd")},
	{"name": "RiverTests", "script": preload("res://scripts/tests/river_tests.gd")},
	{"name": "PondTests", "script": preload("res://scripts/tests/pond_tests.gd")},
	{"name": "IslandTests", "script": preload("res://scripts/tests/island_tests.gd")},
	{"name": "WaterBodyTests", "script": preload("res://scripts/tests/water_body_tests.gd")},
	{"name": "StreamChatTests", "script": preload("res://scripts/tests/stream_chat_tests.gd")},
	{"name": "LodPresetTests", "script": preload("res://scripts/tests/lod_preset_tests.gd")},
]


func _ready() -> void:
	call_deferred("_run_suites")


func _run_suites() -> void:
	var total_checks := 0
	var total_failures := 0
	var requested_suite := ""
	var args := OS.get_cmdline_user_args()
	if not args.is_empty():
		requested_suite = str(args[0]).to_lower()
	for suite_entry in SUITES:
		if requested_suite != "" and str(suite_entry["name"]).to_lower() != requested_suite:
			continue
		print("RUN %s" % suite_entry["name"])
		var suite = suite_entry["script"].new()
		var asserts = TestAssertScript.new()
		suite.run(asserts)
		total_checks += asserts.check_count
		if asserts.has_failures():
			total_failures += asserts.failures.size()
			print("FAIL %s (%d failures)" % [suite_entry["name"], asserts.failures.size()])
			for failure in asserts.failures:
				print("  - %s" % str(failure))
		else:
			print("PASS %s (%d checks)" % [suite_entry["name"], asserts.check_count])
		suite = null
		asserts = null

	print("Test summary: %d checks, %d failures" % [total_checks, total_failures])
	# No queue_free() here. Freeing this node before the await meant the
	# coroutine had no instance left to resume on, so quit() was never reached
	# and the headless process hung until something killed it. The tree is about
	# to quit anyway, so there is nothing worth cleaning up first.
	await get_tree().process_frame
	get_tree().quit(1 if total_failures > 0 else 0)
