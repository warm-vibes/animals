extends RefCounted

## What this process has used of the machine, as Linux tells it: the CPU time spent (user and
## system, every thread) and the memory resident now. Elsewhere, or when the files cannot be read,
## -1.
##
## The files in /proc have no length (`get_length()` is 0), so `get_as_text()` reads nothing: they
## are read line by line. The kernel's clock is taken as 100 ticks a second, Linux's on x86_64.

const CLOCK_TICKS := 100.0
const MAX_LINES := 200


## CPU seconds spent so far.
static func cpu_seconds() -> float:
	var file := FileAccess.open("/proc/self/stat", FileAccess.READ)
	if file == null:
		return -1.0
	var line := file.get_line()
	file.close()
	return cpu_seconds_of(line)


## The resident memory in MB.
static func rss_mb() -> float:
	var file := FileAccess.open("/proc/self/status", FileAccess.READ)
	if file == null:
		return -1.0
	var found := -1.0
	for _index in MAX_LINES:
		var line := file.get_line()
		if line.begins_with("VmRSS:"):
			found = rss_mb_of(line)
			break
		if file.eof_reached():
			break
	file.close()
	return found


## A `/proc/<pid>/stat` line → CPU seconds: fields 14 and 15 (utime, stime). The process's name in
## brackets may hold spaces and brackets of its own, so the fields are counted after the last ')'.
static func cpu_seconds_of(line: String) -> float:
	var close := line.rfind(")")
	if close < 0:
		return -1.0
	var fields := line.substr(close + 1).strip_edges().split(" ", false)
	# After the name the first field is the 3rd (the state): field n is at n - 3.
	if fields.size() < 13 or not fields[11].is_valid_int() or not fields[12].is_valid_int():
		return -1.0
	return float(int(fields[11]) + int(fields[12])) / CLOCK_TICKS


## A `VmRSS:   123456 kB` line → MB.
static func rss_mb_of(line: String) -> float:
	var fields := line.substr(line.find(":") + 1).strip_edges().split(" ", false)
	if fields.is_empty() or not fields[0].is_valid_int():
		return -1.0
	return float(int(fields[0])) / 1024.0
