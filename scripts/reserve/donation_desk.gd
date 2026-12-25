class_name DonationDesk
extends RefCounted

## Paid orders of the reserve's viewers (`reserve.json` `donations`), one at a time and none lost: an
## order waits until its power is ready and the island can bear it, then goes to the world as any
## power does; one that cannot be carried out in `patience_seconds` is given up and told so, and
## whoever took the money gives it back. An order is known by its `id`: the same one twice is one.
##
##     {id, user, power, species?}
##
## The island has no newcomers, so nobody pays a species to its end: a harmful power waits while
## any species is under its floor (`floors`), a litter while its species is at its ceiling or has
## none left, or - a hunter's - while the deer are under theirs.

## The latest settled orders kept, so an order sent again is not carried out again.
const DONE_KEPT := 400

## Orders not settled yet, first come first served: `{id, user, power, species, at, why}`.
var waiting: Array = []
## Orders settled: `{id, ok, reason, at}`, the latest `DONE_KEPT`.
var done: Array = []
## The order the world has and has not answered yet, by id; "" for none.
var given: String = ""
## Until when each species' own bought litter lasts: a second one would only start its year anew.
var _litter_until: Dictionary = {}


## An order taken in; false for one known already or not on the menu.
func take(order: Dictionary, config: Dictionary, now: float) -> bool:
	var id := str(order.get("id", ""))
	if id == "" or knows(id):
		return false
	var power := str(order.get("power", ""))
	var species := str(order.get("species", ""))
	if not config.get("donations", {}).get("menu", {}).has(power):
		_settle(id, false, "unknown", now)
		return false
	waiting.append({"id": id, "user": ViewerBook.clean_shown(str(order.get("user", ""))), "power": power,
		"species": species, "at": now, "why": ""})
	return true


func knows(id: String) -> bool:
	return waiting.any(func(order) -> bool: return order["id"] == id) or done.any(func(order) -> bool: return order["id"] == id)


## The first order that may go now, or {}; the ones out of patience are given up on the way.
func next(session, now: float) -> Dictionary:
	if given != "":
		return {}
	var settings: Dictionary = session.config.get("donations", {})
	for order in waiting.duplicate():
		order["why"] = refusal(session, order, settings, now)
		if order["why"] == "":
			given = order["id"]
			return order
		if order["why"] == "extinct" or now - float(order["at"]) > float(settings.get("patience_seconds", 900.0)):
			_settle(order["id"], false, order["why"], now)
	return {}


## Why `order` has to wait, or "" when it may go.
func refusal(session, order: Dictionary, settings: Dictionary, now: float) -> String:
	var power := str(order["power"])
	var species := str(order["species"])
	var cooling: String = session.manager.world_state.player.refusal(power, now)
	if cooling != "":
		return cooling
	var counts: Dictionary = session.census()
	if counts.is_empty():
		return "no_count"
	var floors: Dictionary = settings.get("floors", {})
	if power == "good_litter":
		if int(counts.get(species, 0)) <= 0:
			return "extinct"
		if now < float(_litter_until.get(species, -INF)):
			return "litter_on"
		if int(counts[species]) >= int(session.config.get("birth_ceilings", {}).get(species, 1 << 30)):
			return "too_many"
		if species in settings.get("hunters", []) and int(counts.get("herbivore", 0)) < int(floors.get("herbivore", 0)):
			return "too_few"
	elif power == "cull":
		if session._cull_species_left() < int(session.config.get("steward", {}).get("cull_floor", 0)):
			return "too_few"
	elif power in settings.get("harmful", []):
		for one in floors.keys():
			if int(counts.get(one, 0)) > 0 and int(counts[one]) < int(floors[one]):
				return "too_few"
	return ""


## The world answered the order given: a cooldown that beat it there leaves it waiting.
func answer(id: String, ok: bool, reason: String, now: float, litter_seconds: float = 0.0) -> void:
	given = ""
	if not ok and reason == PlayerCommands.REFUSED_COOLING:
		return
	for order in waiting:
		if order["id"] == id and ok and order["power"] == "good_litter":
			_litter_until[order["species"]] = now + litter_seconds
	_settle(id, ok, reason, now)


## Nowhere to aim it this moment: it waits its turn again.
func put_back() -> void:
	given = ""


func _settle(id: String, ok: bool, reason: String, now: float) -> void:
	waiting = waiting.filter(func(order) -> bool: return order["id"] != id)
	done.append({"id": id, "ok": ok, "reason": reason, "at": now})
	if done.size() > DONE_KEPT:
		done = done.slice(done.size() - DONE_KEPT)


## An order the world had when it was saved is given again after a load: the world saved had not
## carried it out yet, or its answer is in `done`.
func export_state() -> Dictionary:
	return {"waiting": waiting.duplicate(true), "done": done.duplicate(true), "litter_until": _litter_until.duplicate()}


func import_state(data: Dictionary) -> void:
	waiting = data.get("waiting", []).duplicate(true)
	done = data.get("done", []).duplicate(true)
	_litter_until = data.get("litter_until", {}).duplicate()
	given = ""
