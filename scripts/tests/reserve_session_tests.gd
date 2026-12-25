extends RefCounted

## The reserve's viewers (`ReserveSession`, `ChatCommands`, `ViewerBook`, `VoteRound`,
## `ViewerLink`): chat lines read as commands, names cleaned; a ward taken by the name it has and
## keeps, told, a second asked too soon ignored, a name no one has and one under care already
## refused, «!имя» alone the one the camera follows, a ward let go; namesakes a save kept told
## apart by species, or by the one followed; a vote won and carried out; a fund's perk; a steward's power on the
## focus herd; «!моё» asking the camera for the ward; the session back from a save; lines of
## JSON read off the local port; the director's shots (`ReserveDirector`), a hunter followed out
## before its chase and a hunt not gone to that would be over before the view got there; the overlay's text; and
## the reserve's saves, in slots of its own; a species lost told of, with no newcomers; the
## viewers long unseen forgotten; no cull of the last foxes, the reserve's
## own power settings and a shorter story; a ward's death and young told, the banner's order, the
## tables and the year's summary, the wards' tags; an autosave written in the background; a den
## taken by a pair, not by one fox alone, a moment for the camera.

const Helpers := preload("res://scripts/tests/test_helpers.gd")
const ConfigLoaderScript := preload("res://scripts/core/config_loader.gd")
const ReserveCommandTestsScript := preload("res://scripts/tests/reserve_command_tests.gd")
const ReserveSessionScript := preload("res://scripts/reserve/reserve_session.gd")
const ViewerLinkScript := preload("res://scripts/reserve/viewer_link.gd")
const ReserveDirectorScript := preload("res://scripts/ui/reserve_director.gd")
const ReserveOverlayScript := preload("res://scripts/ui/reserve_overlay.gd")
const StoryBookScript := preload("res://scripts/story/story_book.gd")
const SelectionCardScript := preload("res://scripts/ui/selection_card.gd")
const ReserveBannerScript := preload("res://scripts/ui/reserve_banner.gd")
const ChronicleWindowScript := preload("res://scripts/ui/chronicle_window.gd")
const HelpScreenScript := preload("res://scripts/ui/help_screen.gd")
const ReserveRecordsScript := preload("res://scripts/ui/reserve_records.gd")
const WardTagsScript := preload("res://scripts/ui/ward_tags.gd")
const AT := Vector2(1500.0, 1500.0)


func run(a) -> void:
	_test_reading_the_chat(a)
	_test_a_ward(a)
	_test_namesakes(a)
	_test_a_vote_and_a_fund(a)
	_test_a_steward_and_mine(a)
	_test_the_local_port(a)
	_test_the_director(a)
	_test_the_director_ahead(a)
	_test_the_overlay_text(a)
	_test_its_own_slots(a)
	_test_an_island(a)
	_test_counting_with_a_worker(a)
	_test_forgetting_viewers(a)
	_test_floors_and_ceilings(a)
	_test_paid_orders(a)
	_test_ward_news(a)
	_test_the_banner_and_tables(a)
	_test_upright_fits(a)
	_test_saving_in_the_background(a)
	_test_the_director_hears_a_pair_claim(a)


## Stands in for the game's camera: where it was sent.
class FakeCamera:
	var moved: Array = []
	var center := Vector2.ZERO
	var zoom := 1.0
	var views: Array = []

	func move_to_world_position(position: Vector2, _clear_focus: bool = true) -> void:
		moved.append(position)
		center = position

	func set_view(world_center: Vector2, zoom_factor: float) -> void:
		center = world_center
		zoom = zoom_factor
		views.append([world_center, zoom_factor])

	func view_center() -> Vector2:
		return center

	func zoom_factor() -> float:
		return zoom

	func zoom_to_fit(rect: Rect2) -> float:
		return clampf(800.0 / maxf(1.0, rect.size.x), 0.1, zoom)

	func view_span() -> float:
		return 800.0 / zoom


static func _config() -> Dictionary:
	return ConfigLoaderScript._load_json("res://data/config/reserve.json")


static func _message(user_id: String, user: String, text: String) -> Dictionary:
	return {"platform": "twitch", "user_id": user_id, "user": user, "text": text}


## A reserve world with a herd at `AT`, its session, the lines it told, the story the view keeps
## (whose names the viewers call wards by) and the herd: `[manager, session, lines, book, herd]`.
static func _reserve(seed: int, config: Dictionary) -> Array:
	var manager = Helpers.create_manager_with(ReserveCommandTestsScript._bundle(seed), seed)
	manager.set_lod_enabled(false)
	var herd: Array = Helpers.spawn_herd(manager.world_state, AT, 6, 0)
	var session = ReserveSessionScript.new()
	session.configure(manager, config)
	var book = _story(manager, session)
	var lines: Array = []
	session.told.connect(func(line: Dictionary) -> void: lines.append(str(line["text"])))
	return [manager, session, lines, book, herd]


## The story the view keeps of the manager's world, the session's to find names in.
static func _story(manager, session):
	var book = StoryBookScript.new()
	book.bind(manager)
	book.begin({})
	session.story = book
	return book



func _test_reading_the_chat(a) -> void:
	var config := _config()
	var cases := {"!имя Ветка": ["adopt", "Ветка"], "!ИМЯ   Звёздочка ": ["adopt", "Звёздочка"], "!2": ["vote", "2"],
		"!водопой": ["dig_pond", ""], "!олени": ["team", "herbivore"], "!мое": ["mine", ""], "!моё": ["mine", ""],
		"!имя": ["adopt", ""], "!отпустить": ["release_ward", ""]}
	var right := true
	for text in cases.keys():
		var parsed: Dictionary = ChatCommands.parse(text, config)
		right = right and str(parsed.get("kind", "")) == cases[text][0] and str(parsed.get("arg", "")) == cases[text][1]
	a.is_true(right, "commands read, whatever the case and «ё»")
	a.is_true(ChatCommands.parse("привет всем", config).is_empty() and ChatCommands.parse("!неизвестно", config).is_empty(),
		"talk and unknown words are no commands")
	a.equal([ChatCommands.clean_name("ветка", config), ChatCommands.clean_name("Ве#тка123!", config),
		ChatCommands.clean_name("Абвгдеёжзийклмнопрст", config).length(), ChatCommands.clean_name("Сукин", config),
		ChatCommands.clean_name("123", config)], ["Ветка", "Ветка", 16, "", ""],
		"names cleaned: letters only, capital, cut to length, none of the blocked, nothing from digits")
	a.equal([ViewerBook.clean_shown("  Вася_99 "), ViewerBook.clean_shown("[b]Злой[/b]\n"), ViewerBook.clean_shown("x".repeat(40)).length()],
		["Вася_99", "bЗлой/b", 32], "viewers' names kept clear of markup and cut")


func _test_a_ward(a) -> void:
	var made := _reserve(9931, _config())
	var manager = made[0]
	var session = made[1]
	var lines: Array = made[2]
	var book = made[3]
	var world = manager.world_state
	var deer = made[4][0]
	var name: String = book.name_of(deer)
	session.hear(_message("1", "Вася", "!имя Нетакого"))
	a.is_true(manager.pending_commands().is_empty() and lines == ["Вася, зверя по имени Нетакого нет"],
		"a name no one has: no one taken (%s)" % str(lines))
	session.hear(_message("1", "Вася", "!имя  " + name.to_lower().replace("ё", "е") + " "))
	manager.step_once()
	a.is_true(world.adoptions.has(deer.id) and str(world.adoptions[deer.id]["viewer"]) == "twitch:1"
		and str(world.adoptions[deer.id]["name"]) == name, "the animal of the name, however spelled, the mistake costing no wait")
	a.equal(lines.back(), "Вася — опекун: олень %s" % name, "and told")
	a.is_true(book.name_of(deer) == name and SelectionCardScript.family_line(book, deer).begins_with("Опекун: Вася"),
		"it keeps its name, its card naming its guardian too")
	var feed: Array = book.feed.lines.map(func(line) -> String: return str(line.text))
	a.is_true(feed.has("Вася берёт под опеку: олень %s" % name), "the feed tells it by the viewer's name (%s)" % str(feed))
	session.hear(_message("1", "Вася", "!имя Ещё"))
	a.equal(manager.pending_commands().size(), 0, "a second asked too soon is ignored")
	session.hear(_message("2", "Маша", "!имя " + name))
	a.is_true(manager.pending_commands().is_empty() and lines.back() == "Маша, %s уже под опекой: Вася" % name,
		"one under care already is no one else's (%s)" % str(lines.back()))
	var other = made[4][1]
	manager.select_agent_by_id(other.id, false)
	session.hear(_message("2", "Маша", "!имя"))
	manager.step_once()
	a.is_true(world.adoptions.has(other.id) and str(world.adoptions[other.id]["viewer"]) == "twitch:2"
		and str(world.adoptions[other.id]["name"]) == book.name_of(other), "«!имя» alone: the one the camera follows")
	session.hear(_message("1", "Вася", "!отпустить"))
	manager.step_once()
	a.is_true(not world.adoptions.has(deer.id) and lines.back() == "Вася больше не опекун: олень %s" % name,
		"a ward let go, and told (%s)" % str(lines.back()))
	a.equal(book.name_of(deer), name, "keeping its name")
	session.hear(_message("1", "Вася", "!отпустить"))
	a.is_true(manager.pending_commands().is_empty() and lines.back() == "Вася, подопечного нет", "no ward, nothing to let go")
	Helpers.destroy_manager(manager)


## A save from before names were the world's may keep a deer and a fox both «Огонёк»: the one the
## camera follows answers to it, else the chat is told to say which, and «!имя лис Огонёк» does.
func _test_namesakes(a) -> void:
	var made := _reserve(9944, _config())
	var manager = made[0]
	var session = made[1]
	var lines: Array = made[2]
	var book = made[3]
	var world = manager.world_state
	var deer = made[4][2]
	var fox = Helpers.spawn_predator(world, AT + Vector2(200.0, 0.0))
	var state: Dictionary = book.names.export_state()
	for agent in [deer, fox]:
		state["names"][agent.id] = "Огонёк"
		state["holding"][agent.id] = ["%s:Огонёк" % agent.species_type, 1]
	book.names.import_state(state)
	a.equal(book.find_living("огонек"), [deer.id, fox.id], "both found by the name")
	session.hear(_message("3", "Петя", "!имя Огонёк"))
	a.is_true(manager.pending_commands().is_empty() and str(lines.back()).begins_with("Петя, Огонёк — таких несколько: ")
		and str(lines.back()).contains("лис") and str(lines.back()).contains("Напишите «!имя "), "the chat told to say which (%s)" % str(lines.back()))
	session.hear(_message("3", "Петя", "!имя лис Огонёк"))
	manager.step_once()
	a.is_true(world.adoptions.has(fox.id) and str(world.adoptions[fox.id]["name"]) == "Огонёк", "the species said, the fox it is")
	manager.select_agent_by_id(deer.id, false)
	session.hear(_message("4", "Оля", "!имя Огонёк"))
	manager.step_once()
	a.is_true(world.adoptions.has(deer.id) and str(world.adoptions[deer.id]["viewer"]) == "twitch:4",
		"of namesakes, the one the camera follows")
	a.equal([ReserveSessionScript.species_of_word("Тетёрка"), ReserveSessionScript.species_of_word("лисы"),
		ReserveSessionScript.species_of_word("Огонёк")], ["scavenger", "predator", ""], "a species told by any of its words")
	Helpers.destroy_manager(manager)


func _test_a_vote_and_a_fund(a) -> void:
	var config := _config()
	config["vote"]["every_seconds"] = 1.0
	config["vote"]["open_seconds"] = 1.0
	config["teams"]["every_seconds"] = 3.0
	var made := _reserve(9932, config)
	var manager = made[0]
	var session = made[1]
	var opened := false
	for _tick in range(int(manager.tick_rate * 1.2)):
		manager.step_once()
		session.tick()
		opened = opened or not session.vote.current.is_empty()
	a.is_true(opened and session.vote.current["choices"].size() == 3, "a vote opens on three events")
	session.hear(_message("1", "Вася", "!2"))
	session.hear(_message("2", "Маша", "!2"))
	session.hear(_message("3", "Петя", "!1"))
	session.hear(_message("2", "Маша", "!олени"))
	session.hear(_message("3", "Петя", "!олени"))
	var second_label := str(session.vote.current["choices"][1]["label"])
	for _tick in range(int(manager.tick_rate * 3.5)):
		manager.step_once()
		session.tick()
	var told := "\n".join(made[2])
	a.is_true(told.contains("Голосование: %s" % second_label), "the most votes win and are carried out (%s)" % told)
	a.is_true(told.contains("Фонд оленей"), "the fund with most active members has its perk")
	Helpers.destroy_manager(manager)


func _test_a_steward_and_mine(a) -> void:
	var made := _reserve(9933, _config())
	var manager = made[0]
	var session = made[1]
	var asked: Array = []
	session.focus_requested.connect(func(id: int) -> void: asked.append(id))
	session.hear(_message("5", "Оля", "!водопой"))
	var orders: Array = manager.pending_commands()
	a.is_true(orders.size() == 1 and str(orders[0]["type"]) == "dig_pond"
		and Vector2(orders[0]["params"]["position"]).distance_to(AT) < 1500.0, "a steward's power goes by the focus herd")
	session.hear(_message("5", "Оля", "!имя " + made[3].name_of(made[4][0])))
	manager.step_once()
	session.hear(_message("5", "Оля", "!моё"))
	a.is_true(asked.size() == 1 and manager.world_state.adoptions.has(asked[0]), "«!моё» asks the camera for the ward")
	var saved: Dictionary = session.export_state()
	var again = ReserveSessionScript.new()
	again.import_state(saved)
	a.equal(again.export_state(), saved, "the session comes back from a save")
	Helpers.destroy_manager(manager)


func _test_the_local_port(a) -> void:
	var config := _config()
	config["link"]["port"] = 47899
	var link = ViewerLinkScript.new()
	a.is_true(link.listen(config), "listens on the local port")
	var client := StreamPeerTCP.new()
	client.connect_to_host("127.0.0.1", 47899)
	var got: Array = []
	var sent := false
	for _step in range(200):
		client.poll()
		if not sent and client.get_status() == StreamPeerTCP.STATUS_CONNECTED:
			client.put_data(("{\"platform\":\"youtube\",\"user_id\":\"9\",\"user\":\"Аня\",\"text\":\"!имя Луна\"}\nне json\n").to_utf8_buffer())
			sent = true
		got.append_array(link.poll())
		if got.size() >= 1:
			break
		OS.delay_msec(5)
	a.is_true(got.size() == 1 and str(got[0]["text"]) == "!имя Луна", "a line of JSON read off it, the rest dropped (%s)" % str(got))
	client.disconnect_from_host()
	link.stop()


func _test_the_director(a) -> void:
	var made := _reserve(9934, _config())
	var manager = made[0]
	var session = made[1]
	var world = manager.world_state
	var camera := FakeCamera.new()
	camera.center = AT
	var director = ReserveDirectorScript.new()
	director.configure(manager, camera, session, _config())
	var now := [100000]
	director.clock = func() -> int: return now[0]
	var captions: Array = []
	director.caption_changed.connect(func(text: String, _seconds: float) -> void: captions.append(text))
	var step := func(milliseconds: int) -> void:
		now[0] += milliseconds
		director.update()
	director.update()
	step.call(6000)
	var herd: Dictionary = session.focus_herd()
	var first = manager.get_selected_agent()
	a.is_true(first != null and int(first.group_id) == int(herd["group_id"]) and manager.focus_mode == "flock",
		"with nothing happening it follows the focus herd")
	a.is_true(captions.size() == 1 and str(captions[0]).begins_with(HudText.herd_name("herbivore", int(herd["group_id"]))),
		"and says which herd: %s" % str(captions))
	var deer: Array = world.get_living_agents().filter(func(agent): return agent.species_type == "herbivore")
	var other = deer[deer.size() - 1] if deer[deer.size() - 1].id != first.id else deer[0]
	manager.world_event.emit({"type": "AgentBorn", "agent_id": other.id, "species": "herbivore",
		"position": {"x": other.position.x, "y": other.position.y}, "data": {"reason": "reproduction"}})
	step.call(10000)
	a.equal(director.current_id, first.id, "a birth near does not cut a calm scene")
	var fox = Helpers.spawn_predator(world, AT + Vector2(2600.0, 0.0))
	fox.state = "feed_carcass"
	manager.world_event.emit({"type": "PredationSuccess", "agent_id": fox.id, "other_agent_id": other.id,
		"species": "predator", "position": {"x": fox.position.x, "y": fox.position.y}, "data": {}})
	step.call(1000)
	a.equal(director.current_id, first.id, "a kill far off waits until the scene has had its half minute")
	step.call(20000)
	a.equal(director.current_id, fox.id, "then cuts to it")
	a.is_true(str(captions.back()).begins_with("Добыча: лис"), "saying what it is: %s" % str(captions.back()))
	var scene_zoom: float = camera.zoom
	for _frame in range(50):
		step.call(100)
	var widest := scene_zoom
	for view in camera.views:
		widest = minf(widest, float(view[1]))
	a.is_true(widest < scene_zoom * 0.8 and manager.selected_agent_id == fox.id and is_equal_approx(camera.zoom, scene_zoom),
		"far off, through the map: out to %.2f and back to %.2f, then following" % [widest, camera.zoom])
	session.hear(_message("7", "Лиза", "!имя " + made[3].name_of(made[4][0])))
	manager.step_once()
	session.hear(_message("7", "Лиза", "!моё"))
	var ward := -1
	for id in world.adoptions.keys():
		ward = int(id)
	step.call(1000)
	a.is_true(ward >= 0 and director.current_id != ward, "a viewer's ask lets the scene have a few seconds")
	step.call(8000)
	step.call(6000)
	a.is_true(manager.selected_agent_id == ward and str(captions.back()).contains("Лиза"),
		"then the ward, said whose: %s" % str(captions.back()))
	# The view's world under the worker knows a far sleeper by its group's record only.
	var far := Vector2i(999, 999)
	manager.world_state._sector_states[far] = {"dormant": true, "dormant_aggregates": [
		{"record_ids": [70001, 70002], "record_positions": PackedVector2Array([Vector2(10.0, 20.0), Vector2(123.0, 456.0)])}]}
	a.equal(ReserveDirectorScript.sleeping_position(manager.world_state, 70002), Vector2(123.0, 456.0),
		"a ward asleep far off is found where its group's record has it")
	a.is_true(ReserveDirectorScript.sleeping_position(manager.world_state, 70003) == null, "and one nowhere is not")
	manager.world_state._sector_states.erase(far)
	Helpers.destroy_manager(manager)


## Ahead of the chase: a hungry fox out to hunt near a herd cuts a calm scene after
## `hunt_dwell_seconds`, its scene becomes the hunt's when it starts chasing and says so, the way
## to it is a hurried one; a chase nearly at its end far off is not gone to; a kill reaches the
## director from the world's own bus; a newborn is named as one.
func _test_the_director_ahead(a) -> void:
	var made := _reserve(9938, _config())
	var manager = made[0]
	var session = made[1]
	var world = manager.world_state
	var camera := FakeCamera.new()
	camera.center = AT
	var director = ReserveDirectorScript.new()
	director.configure(manager, camera, session, _config())
	var now := [100000]
	director.clock = func() -> int: return now[0]
	var captions: Array = []
	director.caption_changed.connect(func(text: String, _seconds: float) -> void: captions.append(text))
	var step := func(milliseconds: int) -> void:
		now[0] += milliseconds
		director.update()
	director.update()
	step.call(6000)
	var herd_id: int = director.current_id
	var deer = world.get_agent(herd_id)
	var fox = Helpers.spawn_predator(world, AT + Vector2(520.0, 0.0))
	# Hungry and on patrol, its prey not yet seen: what comes before a hunt.
	fox.hunger = 90.0
	fox.current_action = &"patrol"
	fox.state = "patrol"
	step.call(1000)
	a.equal(director.current_id, herd_id, "a fox out to hunt waits until the calm scene has had its seconds")
	step.call(5000)
	a.equal([director.current_id, str(director.scene.get("kind", ""))], [fox.id, "prowl"],
		"then the view goes to it before any chase")
	a.is_true(str(captions.back()).begins_with("Лис") and str(captions.back()).contains("вышел на охоту"),
		"saying it is out to hunt: %s" % str(captions.back()))
	var moved_at: int = now[0]
	while director.is_moving() and now[0] - moved_at < 5000:
		step.call(100)
	a.is_true(now[0] - moved_at <= int(1400 * 0.6) + 100, "in a hurry: %d ms" % (now[0] - moved_at))
	fox.state = "chase"
	fox.target_agent_id = deer.id
	fox.chase_timer = 0.3
	step.call(100)
	a.is_true(str(director.scene.get("kind", "")) == "hunt" and int(director.scene["weight"]) == ReserveDirectorScript.HUNT_WEIGHT
		and str(captions.back()).begins_with("Охота: лис"), "its chase makes the scene a hunt's: %s" % str(captions.back()))
	fox.state = "feed_carcass"
	fox.current_action = &"scavenge_carcass"
	step.call(1000)
	a.equal(director.current_id, fox.id, "the hunt over, the view lingers on it")
	step.call(7000)
	a.is_true(director.current_id != fox.id, "and then goes on")
	# Far off and nearly done, a chase is not worth the way there; a fresh one is.
	var far_fox = Helpers.spawn_predator(world, AT + Vector2(6000.0, 0.0))
	far_fox.state = "chase"
	far_fox.target_agent_id = deer.id
	far_fox.chase_timer = 13.5
	var ids := func() -> Array: return director.candidates(now[0]).filter(func(c): return str(c["kind"]) == "hunt").map(func(c): return int(c["id"]))
	var late: Array = ids.call()
	far_fox.chase_timer = 0.5
	var fresh: Array = ids.call()
	a.is_true(not late.has(far_fox.id) and fresh.has(far_fox.id), "a far chase nearly done is not gone to, a fresh one is")
	var heard: int = director._moments.size()
	world.emit_event("PredationSuccess", far_fox, deer.id, {})
	a.is_true(director._moments.size() == heard + 1 and str(director._moments.back()["kind"]) == "PredationSuccess",
		"a kill reaches the director from the world's bus")
	a.is_true(director.caption_for("AgentBorn", deer.id, deer, deer.position).begins_with("Пополнение: оленёнок"),
		"a newborn by the young's word: %s" % director.caption_for("AgentBorn", deer.id, deer, deer.position))
	Helpers.destroy_manager(manager)


func _test_the_overlay_text(a) -> void:
	var config := _config()
	config["vote"]["every_seconds"] = 1.0
	var made := _reserve(9935, config)
	var manager = made[0]
	var session = made[1]
	session.tick()
	a.is_true(ReserveOverlayScript.vote_text(session).begins_with("Следующее голосование через 0:01"), "the time to the next vote")
	for _tick in range(int(manager.tick_rate * 1.2)):
		manager.step_once()
		session.tick()
	session.hear(_message("1", "Вася", "!2"))
	var text: String = ReserveOverlayScript.vote_text(session)
	var second := str(session.vote.current["choices"][1]["label"])
	a.is_true(text.begins_with("Голосование, ещё 1:") and text.contains("!2 %s — 1" % second), "the vote open, with its count (%s)" % text)
	session.hear(_message("2", "Маша", "!лисы"))
	a.is_true(ReserveOverlayScript.funds_text(session).contains("лис 1"), "the funds (%s)" % ReserveOverlayScript.funds_text(session))
	session.config["overlay"] = {"help_every_seconds": 0.0, "help_seconds": 20.0}
	var quiet := not ReserveOverlayScript.help_shown(session)
	session.hear(_message("3", "Петя", "!помощь"))
	a.is_true(quiet and ReserveOverlayScript.help_shown(session), "the commands show when a viewer asks, and not by themselves when told never")
	session.config["overlay"] = {"help_every_seconds": 300.0, "help_seconds": 20.0}
	session.help_asked_at = -INF
	a.is_true(ReserveOverlayScript.help_shown(session), "and at the start of every five minutes (%.1f s)" % session.now())
	a.equal([ReserveOverlayScript.clock(59.2), ReserveOverlayScript.clock(125.0)], ["1:00", "2:05"], "the clock")
	var panel = ReserveOverlayScript.new()
	panel.bind(session)
	session.help_asked_at = -INF
	session.config["overlay"] = {"help_every_seconds": 0.0, "help_seconds": 20.0}
	panel.refresh()
	var full_has_funds: bool = panel._funds.text != ""
	panel.compact = true
	a.is_true(full_has_funds and panel._funds.text == "" and panel._table.text == "" and panel._wards.text == ""
		and panel._title.text == ReserveOverlayScript.COMPACT_HINT and panel._hint.text == "",
		"on a phone: where the rules are in the title's place, no tables, no counts")
	panel.free()
	Helpers.destroy_manager(manager)


func _test_its_own_slots(a) -> void:
	var shipped_dir: String = SaveSystem.save_dir
	SaveSystem.save_dir = "user://test_reserve_saves"
	for path in SaveSystem.slot_paths() + SaveSystem.slot_paths(SaveSystem.KIND_RESERVE):
		DirAccess.remove_absolute(ProjectSettings.globalize_path(path))
	var bundle: Dictionary = ReserveCommandTestsScript._bundle(9936)
	bundle["reserve"] = {"selection": {}}
	var manager = Helpers.create_manager_with(bundle, 9936)
	manager.set_lod_enabled(false)
	var herd: Array = Helpers.spawn_herd(manager.world_state, AT, 6, 0)
	var session = ReserveSessionScript.new()
	session.configure(manager, _config())
	var book = _story(manager, session)
	session.hear(_message("1", "Вася", "!олени"))
	session.hear(_message("2", "Маша", "!имя " + book.name_of(herd[0])))
	manager.step_once()
	a.equal(SaveSystem.kind_of(manager), SaveSystem.KIND_RESERVE, "a reserve's world knows its kind")
	SaveSystem.save(manager, {}, "", {}, session.export_state())
	a.is_true(SaveSystem.latest_slot() == "" and SaveSystem.latest_slot(SaveSystem.KIND_RESERVE).get_file() == "reserve_a.dat",
		"it saves to its own slot, which Continue never opens")
	var data: Dictionary = SaveSystem.read(SaveSystem.latest_slot(SaveSystem.KIND_RESERVE))
	var loaded = Helpers.create_manager(9937)
	SaveSystem.restore(loaded, data)
	a.is_true(loaded.world_state.adoptions == manager.world_state.adoptions and loaded.config_bundle.has("reserve")
		and loaded.world_state.player.budget.has("adopt"), "and comes back with its wards and powers")
	a.equal(data.get("reserve", {}), session.export_state(), "and its viewers")
	for path in SaveSystem.slot_paths(SaveSystem.KIND_RESERVE):
		DirAccess.remove_absolute(ProjectSettings.globalize_path(path))
	SaveSystem.save_dir = shipped_dir
	Helpers.destroy_manager(manager)
	Helpers.destroy_manager(loaded)


## The reserve is an island: a species that has none left is told of once, and no one comes.
func _test_an_island(a) -> void:
	var bundle: Dictionary = ReserveCommandTestsScript._bundle(9938)
	bundle["world"]["spawns"]["herbivore_count"] = 10
	var manager = Helpers.create_manager_with(bundle, 9938)
	manager.set_lod_enabled(false)
	var session = ReserveSessionScript.new()
	session.configure(manager, _config())
	var lines: Array = []
	session.told.connect(func(line: Dictionary) -> void: lines.append([str(line["text"]), str(line["kind"])]))
	manager.step_once()
	session.tick()
	a.equal(lines, [], "nothing to tell while every species is alive")
	for agent in manager.world_state.get_living_agents():
		if agent.species_type == "herbivore":
			manager.world_state.kill_agent(agent, "culled")
	for _tick in range(int(manager.tick_rate * 35.0)):
		manager.step_once()
		session.tick()
	a.is_true(lines == [["Оленей на острове больше нет", "extinct"]] and session.lost == ["herbivore"],
		"the last deer gone, told once (%s)" % str(lines))
	for _tick in range(int(manager.tick_rate * 35.0)):
		manager.step_once()
		session.tick()
	a.is_true(lines.size() == 1 and int(session.census().get("herbivore", -1)) == 0 and manager.world_state.player.journal.is_empty(),
		"and no newcomers come, nor is it told again (%s)" % str(lines))
	a.is_true(not session.lost.has("wolf"), "a species the world did not begin with is not lost")
	Helpers.destroy_manager(manager)
	var old: Dictionary = ConfigLoaderScript.load_reserve_bundle(_config())
	old["powers"]["offered"] = ["adopt", "rain", "release", "immigrate"]
	old["balance"]["carcass"]["meat_by_cause"].erase("emigrated")
	old["balance"]["carcass"]["meat_by_cause"]["predation"] = 0.9
	old["species"]["wolf"]["territory"].erase("stay_while_no_room")
	old["species"]["wolf"]["territory"]["emigrate_after_seconds"] = 123.0
	old["species"]["herbivore"]["aging"]["max_age"] = 1200.0
	old["species"]["predator"]["reproduction"]["energy_threshold"] = 70.0
	old["species"]["predator"]["breeding"]["litter_mean"] = 3.0
	old["world"]["grass"]["stubble_fraction"] = 0.05
	old["world"]["grass"]["growth_rate"] = 0.0123
	old["world"]["navigation"].erase("goal_field_expansions_per_tick")
	old["world"]["navigation"]["max_search_cells"] = 1234
	var resumed := ConfigLoaderScript.with_reserve_powers(old, _config())
	var causes: Dictionary = resumed["balance"]["carcass"]["meat_by_cause"]
	a.is_true(resumed["powers"]["offered"].has("good_litter") and not resumed["powers"]["offered"].has("release")
		and causes.has("emigrated") and is_equal_approx(float(causes["predation"]), 0.9),
		"a reserve saved before the island plays on with today's powers, its own balance kept")
	var wolf_territory: Dictionary = resumed["species"]["wolf"]["territory"]
	a.is_true(bool(wolf_territory.get("stay_while_no_room", false)) and is_equal_approx(float(wolf_territory["emigrate_after_seconds"]), 123.0),
		"with the species settings added since, and those it had kept")
	var fresh: Dictionary = ConfigLoaderScript.load_reserve_bundle(_config())
	var stubble := float(_config().get("world", {}).get("grass", {}).get("stubble_fraction", -1.0))
	a.is_true(stubble > 0.05 and is_equal_approx(float(fresh["world"]["grass"]["stubble_fraction"]), stubble)
		and is_equal_approx(float(resumed["world"]["grass"]["stubble_fraction"]), stubble)
		and is_equal_approx(float(resumed["world"]["grass"]["growth_rate"]), 0.0123),
		"the reserve's own settings of its land are today's, new or resumed, the rest of the land's kept (%s)" % str(resumed["world"]["grass"]))
	a.is_true(float(fresh["species"]["herbivore"]["reproduction"]["max_hunger"]) > float(ConfigLoaderScript.load_config_bundle()["species"]["herbivore"]["reproduction"]["max_hunger"]),
		"and its does breed hungrier than elsewhere")
	var navigation: Dictionary = resumed["world"]["navigation"]
	a.is_true(int(navigation.get("goal_field_expansions_per_tick", 0)) == int(_config_world_navigation().get("goal_field_expansions_per_tick", -1))
		and int(navigation["max_search_cells"]) == 1234, "and the route search's settings added since, its own kept")
	a.is_true(is_equal_approx(float(resumed["species"]["herbivore"]["aging"]["max_age"]),
		float(_config()["species"]["herbivore"]["aging"]["max_age"])), "but the reserve's own ways of its animals today's")
	var shipped_fox: Dictionary = ConfigLoaderScript.load_config_bundle()["species"]["predator"]
	for reserve_bundle in [fresh, resumed]:
		var fox: Dictionary = reserve_bundle["species"]["predator"]
		a.is_true(float(fox["reproduction"]["energy_threshold"]) < float(shipped_fox["reproduction"]["energy_threshold"])
			and float(fox["reproduction"]["cooldown"]) > float(shipped_fox["reproduction"]["cooldown"])
			and float(fox["breeding"]["litter_mean"]) < float(shipped_fox["breeding"]["litter_mean"]),
			"and its foxes breed on a rested strength, once a spring and fewer at a time, new or resumed (%s)" % str(fox["reproduction"]))


static func _config_world_navigation() -> Dictionary:
	return ConfigLoaderScript.load_config_bundle()["world"]["navigation"]


## In the game the view's world holds the animals about the camera only: the count is the
## worker's, its stats' totals. Counting the view would have lost every species at the start.
func _test_counting_with_a_worker(a) -> void:
	var bundle: Dictionary = ReserveCommandTestsScript._bundle(9939)
	bundle["world"]["spawns"]["herbivore_count"] = 10
	var manager = Helpers.create_manager_with(bundle, 9939)
	var session = ReserveSessionScript.new()
	session.configure(manager, _config())
	var lines: Array = []
	session.told.connect(func(line: Dictionary) -> void: lines.append(str(line["text"])))
	manager._worker = RefCounted.new()
	manager.stats_system.latest_snapshot = {}
	session._count_species()
	a.is_true(session.census().is_empty() and lines.is_empty(), "nothing counted, nothing lost, before the worker's first count")
	manager.stats_system.latest_snapshot = {"tick": 3, "herbivore_population": 160, "predator_population": 30}
	a.is_true(int(session.census().get("herbivore", 0)) == 160 and int(session.census().get("predator", 0)) == 30,
		"the worker's totals: %s" % str(session.census()))
	session._count_species()
	a.is_true(lines.is_empty() and session.lost.is_empty(), "and none lost where there are plenty: %s" % str(lines))
	manager._worker = null
	Helpers.destroy_manager(manager)


func _test_forgetting_viewers(a) -> void:
	var book = ViewerBook.new()
	for index in range(12):
		book.meet(_message(str(index), "Зритель", "!моё"), float(index))
	book.forget_beyond(10)
	var kept: Array = book.viewers.keys()
	kept.sort()
	a.equal(kept, ["twitch:10", "twitch:11", "twitch:3", "twitch:4", "twitch:5", "twitch:6", "twitch:7", "twitch:8", "twitch:9"],
		"past the limit, the longest unseen are forgotten, down to nine tenths")


func _test_floors_and_ceilings(a) -> void:
	var made := _reserve(9939, _config())
	var manager = made[0]
	var session = made[1]
	session.hear(_message("1", "Вася", "!отстрел"))
	a.is_true(manager.pending_commands().is_empty() and str(made[2][-1]).contains("лис и так мало"),
		"no cull while the foxes are below the floor (%s)" % str(made[2]))
	Helpers.destroy_manager(manager)
	var bundle: Dictionary = ConfigLoaderScript.load_reserve_bundle(_config())
	a.equal(float(bundle["powers"]["powers"]["cull"]["cooldown_seconds"]), 240.0, "the reserve's own power settings")
	var wolves = Helpers.create_manager_with(bundle, 9943)
	a.equal(wolves.world_state.get_reproductive_capacity("wolf"), 24, "wolves are not born past their ceiling in the reserve")
	Helpers.destroy_manager(wolves)
	var lineage = preload("res://scripts/story/lineage.gd").new()
	lineage.capacity = 10
	for id in range(1, 9):
		lineage.note_birth(id, "herbivore", "female", 0.0, 0, [])
		lineage.note_death(id, float(id), "old_age", -1, Vector2.ZERO)
	for id in range(9, 12):
		lineage.note_birth(id, "herbivore", "female", 10.0, 0, [])
	a.is_true(lineage.size() == 9 and not lineage.knows(1) and not lineage.knows(2) and lineage.knows(3),
		"a shorter story forgets the longest dead first")


static func _paid(id: String, power: String, species := "") -> Dictionary:
	return {"donation": {"id": id, "user": "Вася", "power": power, "species": species}}


static func _run(manager, session, seconds: float) -> void:
	for _tick in range(int(manager.tick_rate * seconds)):
		manager.step_once()
		session.tick()


## Paid orders (`DonationDesk`): carried out once and told, the second of a kind waiting out the
## cooldown rather than lost, an order sent again not carried out again - after a save too -, none
## that would finish a species, and one that cannot be given up for its stars to go back.
func _test_paid_orders(a) -> void:
	var config := _config()
	config["donations"]["floors"] = {}
	var made := _reserve(9951, config)
	var manager = made[0]
	var session = made[1]
	session.hear(_paid("one", "bloom"))
	session.hear(_paid("one", "bloom"))
	_run(manager, session, 0.5)
	var told: Array = made[2]
	a.equal(told.filter(func(line) -> bool: return str(line).contains("буйная трава на 90")).size(), 1, "a paid order is carried out once and told (%s)" % str(told))
	a.is_true(session.donations.done.size() == 1 and bool(session.donations.done[0]["ok"]), "and settled")
	session.hear(_paid("one", "bloom"))
	a.is_true(session.donations.waiting.is_empty(), "sent again it is not taken again")
	manager.world_state.player.budget["bloom"]["cooldown_until"] = session.now() + 1.0
	session.hear(_paid("two", "bloom"))
	_run(manager, session, 0.5)
	a.equal(str(session.donations.waiting[0]["why"]), "cooling_down", "the next waits for the power")
	_run(manager, session, 1.0)
	a.is_true(session.donations.waiting.is_empty() and session.donations.done.size() == 2, "and has its turn")
	var kept: Dictionary = session.export_state()
	var again = ReserveSessionScript.new()
	again.import_state(kept)
	a.is_true(again.donations.knows("one") and again.donations.knows("two"), "a save remembers what was carried out")
	session.config["donations"]["floors"] = {"herbivore": 100000}
	session.hear(_paid("three", "drought"))
	session.hear(_paid("four", "good_litter", "wolf"))
	session.hear(_paid("five", "nonsense"))
	_run(manager, session, 0.3)
	var by_id := {}
	for order in session.donations.done:
		by_id[order["id"]] = order
	a.equal(str(session.donations.waiting[0]["why"]), "too_few", "a harmful power waits while a species is low")
	a.is_true(by_id.has("four") and not bool(by_id["four"]["ok"]) and by_id["four"]["reason"] == "extinct", "no litter for a species gone: given up at once")
	a.is_true(by_id.has("five") and not bool(by_id["five"]["ok"]), "nor for what is not on the menu")
	session.config["donations"]["patience_seconds"] = 0.5
	_run(manager, session, 0.6)
	a.is_true(session.donations.waiting.is_empty() and not bool(session.donations.done[-1]["ok"]), "out of patience an order is given up")
	Helpers.destroy_manager(manager)


## Two wards in the herd at `AT`, by Вася and Маша, each by its name: `[manager, session, lines, first, second]`.
static func _two_wards(seed: int) -> Array:
	var made := _reserve(seed, _config())
	var manager = made[0]
	var session = made[1]
	session.hear(_message("1", "Вася", "!имя " + made[3].name_of(made[4][0])))
	session.hear(_message("2", "Маша", "!имя " + made[3].name_of(made[4][1])))
	manager.step_once()
	var ids: Array = manager.world_state.adoptions.keys()
	ids.sort_custom(func(x, y) -> bool: return str(manager.world_state.adoptions[x]["viewer"]) < str(manager.world_state.adoptions[y]["viewer"]))
	return [manager, session, made[2], int(ids[0]), int(ids[1])]


func _test_ward_news(a) -> void:
	var made := _two_wards(9940)
	var manager = made[0]
	var lines: Array = made[2]
	manager.world_event.emit({"type": "AgentReproduced", "agent_id": 999, "data": {"parent_a_id": made[3], "parent_b_id": -1}})
	manager.world_event.emit({"type": "AgentReproduced", "agent_id": 1000, "data": {"parent_a_id": made[3], "parent_b_id": -1}})
	var first := str(manager.world_state.adoptions[made[3]]["name"])
	var second := str(manager.world_state.adoptions[made[4]]["name"])
	a.is_true(lines.count("Потомство у подопечного: %s (Вася)" % first) == 1, "a ward's young told once a litter (%s)" % str(lines))
	manager.world_state.kill_agent(manager.world_state.get_agent(made[4]), "old_age")
	manager.step_once()
	a.is_true(lines.has("Подопечный умер от старости: %s (Маша)" % second), "a ward's death told with its cause (%s)" % str(lines))
	Helpers.destroy_manager(manager)


func _test_the_banner_and_tables(a) -> void:
	var banner = ReserveBannerScript.new()
	banner.hear({"text": "фонд", "kind": "team"})
	banner.hear({"text": "реплика", "kind": "adopt"})
	banner.hear({"text": "смерть", "kind": "ward_death"})
	banner.hear({"text": "голос", "kind": "vote"})
	a.equal(banner.waiting().map(func(item) -> String: return str(item["text"])), ["смерть", "голос", "фонд"],
		"the banner shows the weightiest news first, and only news")
	banner.free()
	var made := _two_wards(9941)
	var manager = made[0]
	var session = made[1]
	var world = manager.world_state
	world.get_agent(made[3]).age = 500.0
	world.get_agent(made[4]).age = 100.0
	var eldest: Array = ReserveRecordsScript.longest_lived(world, 3)
	var first := str(world.adoptions[made[3]]["name"])
	var second := str(world.adoptions[made[4]]["name"])
	a.is_true(eldest.size() == 2 and str(eldest[0]["name"]) == first, "the eldest ward first")
	var book = StoryBookScript.new()
	book.bind(manager)
	book.begin({})
	book.lineage.note_animal(made[4], "herbivore", "male")
	book.lineage.note_birth(5001, "herbivore", "female", 1.0, 0, [made[4]])
	var page: String = ReserveRecordsScript.page_text(1, world, book, session, [120.0, 4])
	a.equal(page, "Большие семьи\n%s (Маша) — 1 потомок" % second, "the biggest families")
	session._count_perk("predator")
	a.is_true(ReserveRecordsScript.page_text(2, world, book, session, [120.0, 4]).contains("Фонд лис — 1 подарок"), "the funds' perks this year")
	a.equal(ReserveRecordsScript.year_summary(1, world, book, session),
		"Итоги года 1: дольше всех живёт %s (Вася), больше всех потомков — %s (Маша), фонд года — лис" % [first, second], "the year's summary")
	a.equal(WardTagsScript._label(world.adoptions[made[3]]), "%s · Вася" % first, "a ward's tag names it and its guardian")
	Helpers.destroy_manager(manager)


## Upright (a 540x960 screen): a ward's short card links to the tree, long news wraps, and the chronicle
## and the help fit the screen - and are as before on a wide one.
func _test_upright_fits(a) -> void:
	var made := _two_wards(9942)
	var manager = made[0]
	var book = StoryBookScript.new()
	book.bind(manager)
	book.begin({})
	var ward = manager.world_state.get_agent(made[3])
	a.equal(SelectionCardScript.compact_family_line(book, ward), "Опекун: Вася · [url=tree:%d]родословная[/url]" % ward.id,
		"the short card: the guardian and the way to the tree")
	var stranger = null
	for agent in manager.world_state.get_living_agents():
		if book.ward_of(agent.id).is_empty():
			stranger = agent
			break
	a.equal(SelectionCardScript.compact_family_line(book, stranger), "", "and nothing for an animal nobody watches over")
	Helpers.destroy_manager(manager)
	var screen := SubViewport.new()
	screen.size = Vector2i(540, 960)
	Engine.get_main_loop().root.add_child(screen)
	var banner = ReserveBannerScript.new()
	screen.add_child(banner)
	banner.compact = true
	banner.hear({"text": "Подопечный погиб: Огонёк_зрителя_Константин — его поймала волчица Белоснежка", "kind": "ward_death"})
	banner._process(0.0)
	a.is_true(banner._label.autowrap_mode != TextServer.AUTOWRAP_OFF and banner._label.custom_minimum_size.x < 540.0 - 2.0 * ReserveBannerScript.SIDE,
		"long news wraps inside the screen (%.0f)" % banner._label.custom_minimum_size.x)
	banner.bottom = 600.0
	banner._process(0.0)
	a.is_true(is_equal_approx(banner.position.y + banner.size.y, 600.0), "and stands on its foot when told to")
	var window = ChronicleWindowScript.new()
	window.set_anchors_preset(Control.PRESET_CENTER)
	window.offset_left = -410.0
	window.offset_top = -290.0
	window.offset_right = 410.0
	window.offset_bottom = 290.0
	screen.add_child(window)
	window.open(-1, "records")
	a.is_true(window.narrow and window.offset_right - window.offset_left <= 540.0 and window._tabs_row.get_parent() == window._root
		and window._tree.custom_minimum_size == Vector2.ZERO and window._records.custom_minimum_size == Vector2.ZERO,
		"upright, the chronicle fills the screen, its tabs under the title")
	var help = HelpScreenScript.new()
	screen.add_child(help)
	a.is_true(help._panel.custom_minimum_size.x <= 540.0 - 2.0 * HelpScreenScript.NARROW_MARGIN and help._tab_grid.visible
		and help._buttons[0].get_parent() == help._tab_grid, "and the help is the screen's width, its sections in a grid")
	screen.size = Vector2i(1600, 900)
	a.is_true(not window.narrow and is_equal_approx(window.offset_left, -410.0) and window._tabs_row.get_parent() == window._header
		and window._tree.custom_minimum_size == ChronicleWindowScript.BODY_SIZE and window._records.custom_minimum_size == ChronicleWindowScript.BODY_SIZE,
		"lying down, the chronicle as the scene has it")
	a.is_true(is_equal_approx(help._panel.custom_minimum_size.x, HelpScreenScript.PANEL_WIDTH) and help._buttons[0].get_parent() == help._tab_row,
		"and the help too")
	screen.free()


func _test_saving_in_the_background(a) -> void:
	var shipped_dir: String = SaveSystem.save_dir
	SaveSystem.save_dir = "user://test_reserve_saves"
	for path in SaveSystem.slot_paths(SaveSystem.KIND_RESERVE):
		DirAccess.remove_absolute(ProjectSettings.globalize_path(path))
	var bundle: Dictionary = ReserveCommandTestsScript._bundle(9942)
	bundle["reserve"] = {"selection": {}}
	var manager = Helpers.create_manager_with(bundle, 9942)
	manager.set_lod_enabled(false)
	var herd: Array = Helpers.spawn_herd(manager.world_state, AT, 6, 0)
	var session = ReserveSessionScript.new()
	session.configure(manager, _config())
	var book = _story(manager, session)
	session.hear(_message("1", "Вася", "!имя " + book.name_of(herd[0])))
	manager.step_once()
	var heard: Array = []
	manager.world_exported.connect(func(world: Dictionary) -> void:
		heard.append(world)
		SaveSystem.save_exported(manager, world, {}, {}, session.export_state()))
	manager.request_world_export()
	SaveSystem.finish_writing()
	var slot := SaveSystem.latest_slot(SaveSystem.KIND_RESERVE)
	var data := SaveSystem.read(slot) if slot != "" else {}
	a.is_true(heard.size() == 1 and not data.is_empty() and data["world"].get("adoptions", {}).size() == 1
		and int(data["tick"]) == manager.current_tick and not FileAccess.file_exists(slot + ".part"),
		"an autosave taken on request and written in the background, whole")
	for path in SaveSystem.slot_paths(SaveSystem.KIND_RESERVE):
		DirAccess.remove_absolute(ProjectSettings.globalize_path(path))
	SaveSystem.save_dir = shipped_dir
	Helpers.destroy_manager(manager)


## A pair taking a den reaches the camera from the world, through the manager's `world_event`; one
## fox taking a slot alone is no pair, and no moment of «Пара заняла участок».
func _test_the_director_hears_a_pair_claim(a) -> void:
	var made := _reserve(9943, _config())
	var manager = made[0]
	var world = manager.world_state
	var fox = Helpers.spawn_predator(world, AT + Vector2(300.0, 0.0))
	var director = ReserveDirectorScript.new()
	director.configure(manager, FakeCamera.new(), made[1], _config())
	var claims := func() -> Array:
		return director._moments.filter(func(moment): return str(moment["kind"]) == "TerritoryClaimed")
	world.emit_event("TerritoryClaimed", fox, -1, {"territory_id": 0, "partner_id": -1})
	a.equal(claims.call().size(), 0, "one fox alone on a den is no moment")
	world.emit_event("TerritoryClaimed", fox, -1, {"territory_id": 0, "partner_id": fox.id + 1000})
	a.equal(claims.call().size(), 1, "a pair taking it is one")
	Helpers.destroy_manager(manager)
