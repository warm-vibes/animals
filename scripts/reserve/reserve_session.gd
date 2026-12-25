class_name ReserveSession
extends RefCounted

## The living reserve's viewers acting on its world (`reserve.json`): a chat line in, an order to
## the world out (`SimulationManager.enqueue_command()`), what came of it told back. Kept apart
## from any window, so the same session runs beside a stream now and on a server later.
##
## - «!имя Огонёк»: the living animal of that name under the viewer's care (`adopt`), one living
##   each; it keeps its name, the one over it on the screen (`StoryBook.find_living()`). «!имя»
##   alone takes the one the camera follows; «!имя лис Огонёк» picks among namesakes a save from
##   before names were the world's still keeps.
## - «!отпустить»: the viewer's living ward let go (`release_ward`).
## - «!моё»: `focus_requested` with the viewer's living ward.
## - «!1», «!2»...: a vote (`VoteRound`); the winner is carried out at the close.
## - «!водопой», «!повести», «!отстрел»: the steward's powers, on the focus herd - a pond by it,
##   a walk to the best grass in reach, a cull of the foxes nearest it.
## - «!олени», «!лисы», «!волки», «!зайцы»: backing a fund; every so often the fund with most
##   active members has its perk carried out - for most, a year of bigger litters (`good_litter`).
##
## Per-viewer cooldowns, in simulated seconds, sit on top of each power's own (`powers.json`).
## The reserve is an island: no one comes from outside, and a species that has none left is told
## of once (`extinct`) and is gone for good.
## A ward's death and a ward's young are told too (`ward_death`, `ward_born`).
## `told` carries a line for the overlay and the banner: `{text, kind}`.

signal told(line: Dictionary)
signal focus_requested(agent_id: int)

const ViewerBookScript := preload("res://scripts/reserve/viewer_book.gd")
const VoteRoundScript := preload("res://scripts/reserve/vote_round.gd")
const ChatCommandsScript := preload("res://scripts/reserve/chat_commands.gd")
const HudTextScript := preload("res://scripts/ui/hud_text.gd")
const DonationDeskScript := preload("res://scripts/reserve/donation_desk.gd")
const POWER_LABELS := {"dig_pond": "водопой", "lead_herd": "поход", "cull": "отстрел"}

var config: Dictionary = {}
var manager = null
## The names the view gives the animals (`StoryBook`), which a viewer calls a ward by; without it
## «!имя» finds no one.
var story = null
var book = ViewerBookScript.new()
var vote = VoteRoundScript.new()
## What viewers paid for (`DonationDesk`), carried out in turn.
var donations = DonationDeskScript.new()
## The herd the reserve looks at, the target of the viewers' powers: `{species, group_id}`; when
## empty, or gone, the biggest herd of deer.
var focus: Dictionary = {}
var _teams_counted_at: float = -1.0
var _census_at: float = -INF
## The species the island has lost, in the order it lost them.
var lost: Array = []
## Orders given and not yet answered: `{seq: {key, user, kind, label}}`.
var _pending: Dictionary = {}
## Each fund's perks this year, `{team: count}`, and the year they count.
var year_perks: Dictionary = {}
var _perks_year: int = -1
## When each ward's young were last told, so a litter is told once.
var _young_told_at: Dictionary = {}
## When a viewer last asked for the rules («!помощь»): the panel shows the commands a while.
var help_asked_at: float = -INF


func configure(new_manager, new_config: Dictionary) -> void:
	manager = new_manager
	config = new_config
	if not manager.world_event.is_connected(_on_world_event):
		manager.world_event.connect(_on_world_event)


func now() -> float:
	return float(manager.simulation_time)


## One chat line from the bridge: `{platform, user_id, user, text}`.
func hear(message: Dictionary) -> void:
	if message.get("donation") is Dictionary:
		donations.take(message["donation"], config, now())
		return
	var viewer: Dictionary = book.meet(message, now())
	book.forget_beyond(int(config.get("viewers_kept", 5000)))
	var key := ViewerBookScript.key_of(message)
	var user := str(viewer.get("name", "")) if str(viewer.get("name", "")) != "" else key
	var command: Dictionary = ChatCommandsScript.parse(str(message.get("text", "")), config)
	if command.is_empty():
		return
	match str(command["kind"]):
		"adopt":
			_adopt(key, user, str(command["arg"]))
		"release_ward":
			_release(key, user)
		"mine":
			_show_mine(key, user)
		"vote":
			vote.cast(key, int(command["arg"]))
		"team":
			_join(key, user, str(command["arg"]))
		"dig_pond", "lead_herd", "cull":
			_steward(key, user, str(command["kind"]))
		"help":
			help_asked_at = now()


## Votes and funds as their times come; call once a tick, or a frame.
func tick() -> void:
	var won: Dictionary = vote.tick(now(), config)
	if not won.is_empty():
		_order(str(won.get("power", "")), won.get("params", {}), {"key": "", "user": "", "kind": "vote",
			"label": str(won.get("label", ""))})
	_count_teams()
	_count_species()
	_carry_out_donations()


## «!имя Огонёк»: the animal of that name, if one lives and no one cares for it, under the viewer's
## care, keeping its name. The cooldown runs from an order given, not from a name mistyped.
func _adopt(key: String, user: String, asked: String) -> void:
	var wait: float = book.wait_for(key, "adopt", float(config.get("cooldowns", {}).get("adopt", 30.0)), now())
	if wait > 0.0:
		return
	if _living_ward(key) >= 0:
		_tell("%s, у вас уже есть подопечный — «!моё» покажет его, «!отпустить» отпустит" % user, "refused")
		return
	var picked := _named(user, asked.strip_edges())
	if picked < 0:
		return
	var name: String = story.name_of_id(picked)
	var ward: Dictionary = manager.world_state.adoptions.get(picked, {})
	if not ward.is_empty() and float(ward.get("died_at", -1.0)) < 0.0:
		_tell("%s, %s уже под опекой: %s" % [user, name, str(ward.get("viewer_name", ""))], "refused")
		return
	book.note(key, "adopt", now())
	_order("adopt", {"viewer": key, "viewer_name": user, "agent_id": picked, "name": name},
		{"key": key, "user": user, "kind": "adopt", "name": name})


## The living animal `asked` names, by id - the one the camera follows when `asked` is empty - or -1,
## told why. Of namesakes the one followed wins; «лис Огонёк» picks by its first word.
func _named(user: String, asked: String) -> int:
	var followed := int(manager.selected_agent_id)
	if asked == "":
		var agent = manager.world_state.get_agent(followed) if followed >= 0 else null
		if story == null or agent == null or not agent.is_alive:
			_tell("%s, камера сейчас ни за кем не следит: напишите имя зверя — «!имя Огонёк»" % user, "refused")
			return -1
		return followed
	var found: Array = [] if story == null else story.find_living(asked)
	var space := asked.find(" ")
	if found.is_empty() and space > 0 and story != null:
		var species := species_of_word(asked.left(space))
		if species != "":
			found = story.find_living(asked.substr(space + 1)).filter(func(id) -> bool: return _species_of(id) == species)
	if found.size() > 1 and found.has(followed):
		return followed
	if found.is_empty():
		var shown := ChatCommandsScript.clean_name(asked, config)
		_tell("%s, зверя по имени %s нет" % [user, shown] if shown != "" else "%s, зверя с таким именем нет" % user, "refused")
		return -1
	if found.size() > 1:
		var name: String = story.name_of_id(int(found[0]))
		var kinds: Array = found.map(func(id) -> String: return HudTextScript.animal_noun(_species_of(id), _sex_of(id)))
		_tell("%s, %s — таких несколько: %s. Напишите «!имя %s %s»" % [user, name, ", ".join(kinds), kinds[0], name], "refused")
		return -1
	return int(found[0])


## The species a word of the chat names - «лис», «тетёрка», «олени» - or "".
static func species_of_word(word: String) -> String:
	var wanted := word.to_lower().replace("ё", "е")
	for species in HudTextScript.ANIMALS.keys():
		var words: Dictionary = HudTextScript.ANIMALS[species]
		var forms: Array = [words["male"], words["female"], words["young"], words["all"]] + words["count"] + words["young_count"]
		for form in forms:
			if str(form).to_lower().replace("ё", "е") == wanted:
				return str(species)
	return ""


func _species_of(agent_id: int) -> String:
	var agent = manager.world_state.get_agent(agent_id)
	return str(agent.species_type) if agent != null else str(story.lineage.entry(agent_id).get("species", ""))


func _sex_of(agent_id: int) -> String:
	var agent = manager.world_state.get_agent(agent_id)
	return str(agent.sex) if agent != null else str(story.lineage.entry(agent_id).get("sex", ""))


## The viewer's living ward, by id, or -1.
func _living_ward(key: String) -> int:
	for id in manager.world_state.adoptions.keys():
		var ward: Dictionary = manager.world_state.adoptions[id]
		if str(ward.get("viewer", "")) == key and float(ward.get("died_at", -1.0)) < 0.0:
			return int(id)
	return -1


## «!отпустить»: the viewer's living ward let go, so another may be taken.
func _release(key: String, user: String) -> void:
	if _living_ward(key) < 0:
		_tell("%s, подопечного нет" % user, "refused")
		return
	_order("release_ward", {"viewer": key}, {"key": key, "user": user, "kind": "release_ward"})


func _show_mine(key: String, user: String) -> void:
	var id := _living_ward(key)
	if id >= 0:
		focus_requested.emit(id)
		_tell("%s: ваш подопечный — %s" % [user, str(manager.world_state.adoptions[id].get("name", ""))], "mine")
		return
	_tell("%s, подопечного нет: «!имя» и имя зверя возьмёт его под опеку" % user, "refused")


func _join(key: String, user: String, team: String) -> void:
	var funds: Dictionary = config.get("teams", {}).get("funds", {})
	if not funds.has(team):
		return
	if book.wait_for(key, "team", float(config.get("cooldowns", {}).get("team", 60.0)), now()) > 0.0:
		return
	book.note(key, "team", now())
	book.join(key, team)
	_tell("%s болеет за %s" % [user, str(funds[team].get("label", team)).trim_prefix("Фонд ")], "join")


func _steward(key: String, user: String, power: String) -> void:
	if book.wait_for(key, "power", float(config.get("cooldowns", {}).get("power", 180.0)), now()) > 0.0:
		return
	var herd := focus_herd()
	if herd.is_empty():
		return
	var steward: Dictionary = config.get("steward", {})
	if power == "dig_pond" and manager.world_state.player.ponds.size() >= int(steward.get("max_ponds", 1 << 30)):
		_tell("%s: водоёмов в заповеднике уже довольно" % user, "refused")
		return
	if power == "cull" and _cull_species_left() < int(steward.get("cull_floor", 0)):
		_tell("%s: лис и так мало — отстрел подождёт" % user, "refused")
		return
	var params := _steward_target(power, herd)
	if params.is_empty():
		_tell("%s: %s сейчас некуда" % [user, POWER_LABELS.get(power, power)], "refused")
		return
	book.note(key, "power", now())
	_order(power, params, {"key": key, "user": user, "kind": power,
		"label": HudTextScript.herd_name(str(herd["species"]), int(herd["group_id"]))})


## Where a steward's power goes for the focus herd, as the order's params; {} when nowhere will do.
func _steward_target(power: String, herd: Dictionary) -> Dictionary:
	var world = manager.world_state
	var center: Vector2 = herd["center"]
	match power:
		"dig_pond":
			for ring in range(1, 10):
				for index in range(ring * 6):
					var spot: Vector2 = center + Vector2.from_angle(TAU * float(index) / float(ring * 6)) \
						* world.player_pond_radius() * 1.5 * float(ring)
					if world.dig_pond_refusal(spot) == "":
						return {"position": spot}
		"cull":
			var foxes: Array = world.cull_candidates(center, world.resource_system.world_size.length(),
				world.player.settings("cull").get("species", ["predator"]))
			if not foxes.is_empty():
				var nearest: Array = foxes[0]
				return {"position": nearest[2].position if nearest[2] != null else Vector2(nearest[4].get("position", center))}
		"lead_herd":
			var goal := _best_grass_in_reach(center)
			if goal.is_finite():
				return {"position": goal, "species": str(herd["species"]), "group_id": int(herd["group_id"])}
	return {}


## The point within the lead's reach, round the herd, with most grass near it that the herd can walk
## to; `Vector2.INF` when none.
func _best_grass_in_reach(center: Vector2) -> Vector2:
	var world = manager.world_state
	var settings: Dictionary = world.player.settings("lead_herd")
	var reach := float(settings.get("max_distance", 2400.0)) * 0.8
	var radius: float = world._pasture_radius("herbivore")
	var candidates: Array = []
	for ring in [0.5, 1.0]:
		for index in range(12):
			var goal: Vector2 = world.clamp_position(center + Vector2.from_angle(TAU * float(index) / 12.0) * reach * ring)
			if world.terrain_system.is_walkable_position(goal):
				candidates.append([world._forage_within(goal, radius), index + int(ring * 100.0), goal])
	candidates.sort_custom(func(a, b): return a[0] > b[0] or (a[0] == b[0] and a[1] < b[1]))
	var start: Vector2 = world.get_nearest_walkable_position(center)
	for candidate in candidates.slice(0, 4):
		var route: Dictionary = world.terrain_system.find_path(start, candidate[2])
		if bool(route.get("reachable", false)) and float(route.get("cost", INF)) <= float(settings.get("max_route", INF)):
			return candidate[2]
	return Vector2.INF


## The focus herd as `{species, group_id, center, count}`: the one set, while it has anyone, else
## the biggest herd of deer (the lower id on a tie); {} without any.
func focus_herd() -> Dictionary:
	var world = manager.world_state
	if not focus.is_empty():
		var located: Dictionary = HerdReadout.locate(world, str(focus.get("species", "")), int(focus.get("group_id", -1)))
		if int(located["count"]) > 0:
			return {"species": str(focus["species"]), "group_id": int(focus["group_id"]), "center": located["center"],
				"count": int(located["count"])}
	var census := {}
	for agent in world.get_living_agents():
		if agent != null and agent.is_alive and agent.species_type == "herbivore" and int(agent.group_id) >= 0:
			census[int(agent.group_id)] = int(census.get(int(agent.group_id), 0)) + 1
	for sector in world._sector_states.values():
		for record in sector.get("dormant_records", []):
			if str(record.get("species_type", "")) == "herbivore" and int(record.get("group_id", -1)) >= 0:
				census[int(record["group_id"])] = int(census.get(int(record["group_id"]), 0)) + 1
	var best := -1
	for group in census.keys():
		if best < 0 or int(census[group]) > int(census[best]) or (int(census[group]) == int(census[best]) and int(group) < best):
			best = int(group)
	if best < 0:
		return {}
	var where: Dictionary = HerdReadout.locate(world, "herbivore", best)
	return {"species": "herbivore", "group_id": best, "center": where["center"], "count": int(where["count"])}


## Every `teams.every_seconds` each fund counts its members active since the last count; the fund
## with most (at least `min_members`, the first in `funds` on a tie) has its perk carried out.
func _count_teams() -> void:
	var settings: Dictionary = config.get("teams", {})
	var every := float(settings.get("every_seconds", 300.0))
	if _teams_counted_at < 0.0:
		_teams_counted_at = now()
		return
	if now() < _teams_counted_at + every:
		return
	var counts: Dictionary = book.active_teams(_teams_counted_at)
	_teams_counted_at = now()
	var funds: Dictionary = settings.get("funds", {})
	var winner := ""
	for team in funds.keys():
		var members := int(counts.get(team, 0))
		if members >= int(settings.get("min_members", 1)) and (winner == "" or members > int(counts.get(winner, 0))):
			winner = str(team)
	if winner == "":
		return
	var perk: Dictionary = funds[winner].get("perk", {})
	_order(str(perk.get("power", "")), perk.get("params", {}), {"key": "", "user": "", "kind": "team",
		"label": str(funds[winner].get("label", winner)), "members": int(counts[winner])})
	_count_perk(winner)


## A fund's perk counted for this year (`year_perks`), the count begun anew each year.
func _count_perk(team: String) -> void:
	var year := int(manager.world_state.climate.year)
	if year != _perks_year:
		_perks_year = year
		year_perks.clear()
	year_perks[team] = int(year_perks.get(team, 0)) + 1


## Every `census_seconds`, each species the world began with that has none left, awake or asleep,
## is told of once - «Волков на острове больше нет» - and kept in `lost`.
func _count_species() -> void:
	if now() < _census_at + float(config.get("census_seconds", 30.0)):
		return
	var counts := census()
	if counts.is_empty():
		return
	_census_at = now()
	var spawns: Dictionary = manager.world_state.config_bundle.get("world", {}).get("spawns", {})
	for species in manager.world_state.species_registry.ids():
		if int(spawns.get("%s_count" % species, 0)) <= 0 or int(counts.get(species, 1)) > 0 or species in lost:
			continue
		lost.append(species)
		var many := str(HudTextScript.ANIMALS.get(species, {}).get("count", ["", "", species])[2])
		_tell("%s на острове больше нет" % (many.left(1).to_upper() + many.substr(1)), "extinct")


## How many are left of the species a cull takes.
func _cull_species_left() -> int:
	var counts := census()
	var left := 0
	for species in manager.world_state.player.settings("cull").get("species", ["predator"]):
		left += int(counts.get(str(species), 0))
	return left


## How many of each species live, awake or asleep: `{species: count}`. In the game the view's world
## holds the animals about the camera only, the sleeping ones staying with the worker, so the
## count is the stats' (`<species>_population`, from the worker each tick); stepped inline, as in a
## test or a soak, the world itself is counted, every species in it, none left as 0. Empty while
## the stats have no count yet.
func census() -> Dictionary:
	var world = manager.world_state
	var counts := {}
	if manager.get("_worker") != null:
		var snapshot: Dictionary = manager.stats_system.latest_snapshot
		for species in world.species_registry.ids():
			if snapshot.has("%s_population" % species):
				counts[species] = int(snapshot["%s_population" % species])
		return counts
	for species in world.species_registry.ids():
		counts[species] = 0
	for agent in world.get_living_agents():
		if agent != null and agent.is_alive:
			counts[agent.species_type] = int(counts.get(agent.species_type, 0)) + 1
	for sector in world._sector_states.values():
		for record in sector.get("dormant_records", []):
			var species := str(record.get("species_type", ""))
			counts[species] = int(counts.get(species, 0)) + 1
	return counts


## The next paid order that may go, given to the world; its answer comes as any power's does.
func _carry_out_donations() -> void:
	var order: Dictionary = donations.next(self, now())
	if order.is_empty():
		return
	var params := {}
	if order["power"] == "good_litter":
		params = {"species": order["species"]}
	elif order["power"] == "cull":
		var herd := focus_herd()
		params = _steward_target("cull", herd) if not herd.is_empty() else {}
		if params.is_empty():
			donations.put_back()
			return
	_order(str(order["power"]), params, {"key": "", "user": str(order["user"]), "kind": "donation", "id": str(order["id"]),
		"power": str(order["power"]), "species": str(order["species"])})


## «Вася: ливень — водоёмы полнее».
func _donation_text(about: Dictionary) -> String:
	var item: Dictionary = config.get("donations", {}).get("menu", {}).get(str(about["power"]), {})
	var text := str(item.get("told", item.get("label", about["power"])))
	return "%s: %s" % [str(about["user"]), text.replace("{вид}", HudTextScript.animals_label(str(about["species"])))]


func _order(power: String, params: Dictionary, about: Dictionary) -> void:
	if power == "":
		return
	var seq: int = manager.enqueue_command(power, params)
	_pending[seq] = about


func _on_world_event(event: Dictionary) -> void:
	match str(event.get("type", "")):
		"AgentDied":
			_hear_ward_death(event)
			return
		"AgentReproduced", "AgentBorn":
			_hear_ward_young(event)
			return
		"PlayerCommand":
			pass
		_:
			return
	var data: Dictionary = event.get("data", {})
	var seq := int(data.get("seq", -1))
	if not _pending.has(seq):
		return
	var about: Dictionary = _pending[seq]
	_pending.erase(seq)
	var ok := bool(data.get("ok", false))
	var user := str(about.get("user", ""))
	match str(about.get("kind", "")):
		"adopt":
			if ok:
				var noun: String = HudTextScript.animal_noun(str(data.get("species", "")), "")
				_tell("%s — опекун: %s %s" % [user, noun, str(data.get("name", ""))], "adopt")
			elif str(data.get("reason", "")) == PlayerCommands.REFUSED_HAS_WARD:
				_tell("%s, у вас уже есть подопечный — «!моё» покажет его, «!отпустить» отпустит" % user, "refused")
			else:
				_tell("%s, %s уже под опекой или не дожил" % [user, str(about.get("name", ""))], "refused")
		"release_ward":
			if ok:
				var noun: String = HudTextScript.animal_noun(str(data.get("species", "")), "")
				_tell("%s больше не опекун: %s %s" % [user, noun, str(data.get("name", ""))], "release")
		"donation":
			donations.answer(str(about["id"]), ok, str(data.get("reason", "")), now(), float(data.get("seconds", 0.0)))
			if ok:
				_tell(_donation_text(about), "donation")
		"vote":
			_tell("Голосование: %s%s" % [str(about.get("label", "")), "" if ok else " — не вышло"], "vote")
		"team":
			_tell("%s: %s%s" % [str(about.get("label", "")), _perk_text(data), "" if ok else " — не вышло"], "team")
		_:
			var kind := str(about.get("kind", ""))
			_tell("%s: %s — %s%s" % [user, POWER_LABELS.get(kind, kind), str(about.get("label", "")), "" if ok else ", не вышло"], "power")


## «Подопечный погиб: Ветка (Вася) — задрал волк», «Подопечный умер от старости: …».
func _hear_ward_death(event: Dictionary) -> void:
	var data: Dictionary = event.get("data", {})
	var id := int(event.get("agent_id", -1))
	if id < 0:
		id = int(data.get("record_id", -1))
	var ward: Dictionary = manager.world_state.adoptions.get(id, {})
	if ward.is_empty():
		return
	var who := _ward_text(ward)
	match str(data.get("cause", "")):
		"predation":
			var killer = manager.world_state.get_agent(int(event.get("other_agent_id", -1)))
			var species := str(killer.species_type) if killer != null else str(data.get("killer_species", ""))
			var sex := str(killer.sex) if killer != null else str(data.get("killer_sex", ""))
			var verb := "задрала" if sex == "female" else "задрал"
			_tell("Подопечный погиб: %s — %s %s" % [who, verb, HudTextScript.animal_noun(species, sex)] if species != ""
				else "Подопечный погиб: %s" % who, "ward_death")
		"old_age":
			_tell("Подопечный умер от старости: %s" % who, "ward_death")
		"starvation":
			_tell("Подопечный умер от голода: %s" % who, "ward_death")
		"thirst":
			_tell("Подопечный умер от жажды: %s" % who, "ward_death")
		_:
			_tell("Подопечный погиб: %s" % who, "ward_death")


## «Потомство у подопечного: Ветка (Вася)», once a litter: a parent's young are told again no
## sooner than a minute later.
func _hear_ward_young(event: Dictionary) -> void:
	var data: Dictionary = event.get("data", {})
	for key in ["parent_a_id", "parent_b_id", "mother_id", "father_id"]:
		var parent := int(data.get(key, -1))
		var ward: Dictionary = manager.world_state.adoptions.get(parent, {})
		if ward.is_empty() or float(ward.get("died_at", -1.0)) >= 0.0:
			continue
		if now() < float(_young_told_at.get(parent, -INF)) + 60.0:
			continue
		_young_told_at[parent] = now()
		_tell("Потомство у подопечного: %s" % _ward_text(ward), "ward_born")


static func _ward_text(ward: Dictionary) -> String:
	var guardian := str(ward.get("viewer_name", ""))
	return str(ward.get("name", "")) if guardian == "" else "%s (%s)" % [str(ward.get("name", "")), guardian]


static func _perk_text(data: Dictionary) -> String:
	match str(data.get("power", "")):
		"bloom":
			return "буйная трава"
		"good_litter":
			return "удачный выводок на год"
	return str(data.get("power", ""))


func _tell(text: String, kind: String) -> void:
	told.emit({"text": text, "kind": kind, "time": now()})


func export_state() -> Dictionary:
	return {"book": book.export_state(), "vote": vote.export_state(), "focus": focus.duplicate(true),
		"teams_counted_at": _teams_counted_at, "lost": lost.duplicate(), "year_perks": year_perks.duplicate(),
		"perks_year": _perks_year, "donations": donations.export_state()}


func import_state(data: Dictionary) -> void:
	book.import_state(data.get("book", {}))
	vote.import_state(data.get("vote", {}))
	focus = data.get("focus", {}).duplicate(true)
	_teams_counted_at = float(data.get("teams_counted_at", -1.0))
	lost = data.get("lost", []).duplicate()
	year_perks = data.get("year_perks", {}).duplicate()
	_perks_year = int(data.get("perks_year", -1))
	donations.import_state(data.get("donations", {}))
