extends SceneTree

## The reserve's map as pictures for viewers who draw the animals themselves (`reserve_server.gd`):
## the game's own ground and scenery, drawn from the newest save by the game's own shaders at one
## pixel per pixel of the art, in square tiles - the ground, and apart from it the trees and stones,
## which stand over the animals. Heavy for a server without a graphics card, so it is done once in a
## while and not for every frame of every viewer.
##
##   xvfb-run godot --path . --rendering-driver opengl3 --resolution 1080x1080 \
##       --script res://scripts/server/map_shots.gd -- --reserve <out folder>
##
## Run it with a home of its own holding a copy of the save: the scene it opens keeps saves too.
## Writes `ground_<x>_<y>.webp`, `over_<x>_<y>.webp`, the whole island small (`whole.webp`, what a viewer sees
## until the tiles come) and, last, `map.json`.

const TILE := 1080
## World units per pixel: the size of an art pixel on the usual cell of 96 units.
const UNITS := 3.0
const SETTLE := 2
## A tile's side in the whole island's picture.
const SMALL := 180

var out := ""
var main = null


func _initialize() -> void:
	out = OS.get_cmdline_user_args()[-1]
	DirAccess.make_dir_recursive_absolute(out)
	main = load("res://scenes/main/main.tscn").instantiate()
	get_root().add_child(main)
	_shoot.call_deferred()


func _shoot() -> void:
	while main.reserve_session == null or main.simulation_manager.world_state == null:
		await process_frame
	var manager = main.simulation_manager
	manager.paused = true
	for _i in range(6):   # the tick in flight comes in, the scenery is built
		await process_frame
	while manager.is_worker_tick_in_flight():
		await process_frame
	main.set_process(false)
	main.set_physics_process(false)
	main.get_node("CanvasLayer").visible = false
	for name in ["WorldView", "OverlayRenderer", "PlaceLabels", "PowerTargeting", "DayNightTint"]:
		main.get_node(name).visible = false
	main.day_night_tint.color = Color.WHITE
	var world = manager.world_state
	var bounds: Rect2 = world.bounds
	manager.clear_focus()
	manager.select_agent_by_id(-1, false)
	main.agent_renderer.show_selection_ring = false
	world.living_agents.clear()
	world.agents.clear()
	world.carcasses.clear()
	for sector in world._sector_states.values():
		sector["dormant_records"] = []
		sector["dormant_aggregates"] = []
	var window := get_root()
	window.content_scale_mode = Window.CONTENT_SCALE_MODE_DISABLED
	window.size = Vector2i(TILE, TILE)
	var camera: Camera2D = main.world_camera
	camera.set_process(false)
	camera.position_smoothing_enabled = false
	camera.zoom = Vector2.ONE / UNITS
	var span := float(TILE) * UNITS
	var columns := ceili(bounds.size.x / span)
	var rows := ceili(bounds.size.y / span)
	var whole := Image.create(columns * SMALL, rows * SMALL, false, Image.FORMAT_RGB8)
	for pass_name in ["ground", "over"]:
		var ground: bool = pass_name == "ground"
		main.terrain_tiles.visible = ground
		main.ground_traces.visible = ground
		main.agent_renderer.visible = not ground
		window.transparent_bg = not ground
		for y in range(rows):
			for x in range(columns):
				camera.global_position = bounds.position + Vector2(x + 0.5, y + 0.5) * span
				camera.force_update_scroll()
				main.agent_renderer.request_refresh()
				for _i in range(SETTLE):
					await process_frame
				await RenderingServer.frame_post_draw
				var image := window.get_texture().get_image()
				var path := out.path_join("%s_%d_%d.webp" % [pass_name, x, y])
				if ground:
					image.convert(Image.FORMAT_RGB8)
					image.save_webp(path, true, 0.86)
					image.resize(SMALL, SMALL, Image.INTERPOLATE_LANCZOS)
					whole.blit_rect(image, Rect2i(0, 0, SMALL, SMALL), Vector2i(x, y) * SMALL)
				else:
					image.save_webp(path)
	whole.save_webp(out.path_join("whole.webp"), true, 0.8)
	var file := FileAccess.open(out.path_join("map.json"), FileAccess.WRITE)
	file.store_string(JSON.stringify({"tile": TILE, "units": UNITS, "columns": columns, "rows": rows, "whole": true, "seed": manager.seed}))
	file.close()
	print("map: %d x %d tiles" % [columns, rows])
	quit()
