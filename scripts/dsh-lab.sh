#!/usr/bin/env bash
# Isolated DSH instance for experiments: own DSH_HOME, own port, loopback only.
# Production (~/.dsh, :3080/:3081, passkey gate) is never touched.
#
# Usage: dsh-lab.sh setup [--count N] | start | stop | status | url
set -uo pipefail

LAB_HOME="${DSH_LAB_HOME:-/home/${USER}/.dsh-lab}"
LAB_PORT="${DSH_LAB_PORT:-3180}"
LAB_UNIT="dsh-lab"
PROD_HOME="/home/${USER}/.dsh"
DSH_BIN="/home/${USER}/.npm-global/bin/dsh"

die() { printf '%s\n' "$*" >&2; exit 1; }

build_samples() {
	local count="${1:-6}"
	python3 - "$PROD_HOME" "$LAB_HOME" "$count" <<'PY'
import glob, json, os, shutil, sys, datetime

prod, lab, count = sys.argv[1], sys.argv[2], int(sys.argv[3])
files = glob.glob(os.path.join(prod, 'sessions', '*', '*', 'session.v4.jsonl.zstd'))
if not files:
    sys.exit('no production sessions to sample')
files.sort(key=os.path.getsize, reverse=True)

# A few of the largest (the slow cases) plus one near the median (the common case).
sizes = sorted(os.path.getsize(f) for f in files)
median_size = sizes[len(sizes) // 2]
chosen = files[: max(1, count - 1)]
median = min(files, key=lambda f: abs(os.path.getsize(f) - median_size))
if median not in chosen:
    chosen.append(median)

dst_sessions = os.path.join(lab, 'sessions')
os.makedirs(dst_sessions, exist_ok=True)
projects: dict[str, list[str]] = {}
copied = 0
for src in chosen:
    session_dir = os.path.dirname(src)
    project = os.path.basename(os.path.dirname(session_dir))
    session_id = os.path.basename(session_dir)
    target = os.path.join(dst_sessions, project, session_id)
    os.makedirs(os.path.dirname(target), exist_ok=True)
    if not os.path.isdir(target):
        # Copy, never hardlink: experiments may append to these logs.
        shutil.copytree(session_dir, target)
        copied += 1
    projects.setdefault(project, []).append(session_id)

now = datetime.datetime.now(datetime.timezone.utc).astimezone().isoformat(timespec='seconds')
workspaces = {}
for project, ids in projects.items():
    wid = f"lab-{abs(hash(project)) % (10**12):012d}"
    workspaces[wid] = {
        'path': os.path.join(os.path.expanduser('~'), 'lab', project),
        'title': f"lab · {project[:40]}",
        'sessionIds': sorted(ids),
        'createdAt': now,
        'updatedAt': now,
    }

storages = os.path.join(lab, 'storages')
os.makedirs(storages, exist_ok=True)
unit = {'name': 'workspace', 'version': 2}
doc = {
    'unit': unit,
    'global': {
        'initialized': True,
        'defaultWorkspaceId': next(iter(workspaces)),
        'workspaceIds': sorted(workspaces),
        'archivedSessionIds': [],
        'pinnedSessionIds': [],
    },
    'tables': {'workspaces': workspaces},
}
with open(os.path.join(storages, 'workspace.json'), 'w') as fh:
    json.dump(doc, fh, ensure_ascii=False, indent=2)

print(f"copied {copied} session dir(s) across {len(workspaces)} workspace(s)")
PY
}

cmd_setup() {
	local count=6
	while [ $# -gt 0 ]; do
		case "$1" in
			--count) count="${2:?--count needs a number}"; shift 2 ;;
			*) die "unknown option: $1" ;;
		esac
	done
	[ -d "$PROD_HOME/sessions" ] || die "no production sessions at $PROD_HOME/sessions"
	mkdir -p "$LAB_HOME"
	printf 'building %s\n' "$LAB_HOME"
	build_samples "$count"
	printf 'do not run setup while the lab is up\n'
}

cmd_start() {
	systemctl --user is-active "$LAB_UNIT.service" >/dev/null 2>&1 && { printf 'already running\n'; exit 0; }
	[ -d "$LAB_HOME" ] || die "run 'setup' first"
	systemctl --user reset-failed "$LAB_UNIT.service" 2>/dev/null
	# env -i keeps the login environment's credentials out of the lab.
	# bwrap enforces read-only production homes; systemd's ReadOnlyPaths does
	# nothing for user services here (verified: a write succeeded and leaked).
	systemd-run --user --unit="$LAB_UNIT" --collect \
		/usr/bin/env -i "HOME=/home/${USER}" "DSH_HOME=$LAB_HOME" \
		"PATH=/home/${USER}/.npm-global/bin:/usr/local/bin:/usr/bin:/bin" \
		/usr/bin/bwrap --dev-bind / / \
		--ro-bind "$PROD_HOME" "$PROD_HOME" \
		--ro-bind /home/${USER}/.dsh-agentrouter /home/${USER}/.dsh-agentrouter \
		--chdir /home/${USER} \
		"$DSH_BIN" web --host 127.0.0.1 --port "$LAB_PORT" --no-open >/dev/null \
		|| die "failed to start $LAB_UNIT"
	printf 'starting %s on 127.0.0.1:%s\n' "$LAB_UNIT" "$LAB_PORT"
	for _ in $(seq 1 45); do
		sleep 1
		code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 2 "http://127.0.0.1:$LAB_PORT/" 2>/dev/null || echo 000)
		# 401 is the normal answer: the lab serves without a token until one is read.
		case "$code" in
			200 | 302 | 303 | 401) printf 'ready (HTTP %s)\n' "$code"; return 0 ;;
		esac
	done
	die "lab did not answer on :$LAB_PORT (journalctl --user -u $LAB_UNIT)"
}

cmd_stop() { systemctl --user stop "$LAB_UNIT.service" 2>/dev/null; printf 'stopped\n'; }

cmd_status() {
	printf 'unit: %s\n' "$(systemctl --user is-active "$LAB_UNIT.service" 2>/dev/null)"
	printf 'home: %s (%s)\n' "$LAB_HOME" "$(du -sh "$LAB_HOME" 2>/dev/null | cut -f1)"
	printf 'port: %s -> HTTP %s\n' "$LAB_PORT" "$(curl -s -o /dev/null -w '%{http_code}' --max-time 2 "http://127.0.0.1:$LAB_PORT/" 2>/dev/null || echo 000)"
	printf 'sessions: %s\n' "$(find "$LAB_HOME/sessions" -name 'session.v4.jsonl.zstd' 2>/dev/null | wc -l)"
}

case "${1:-}" in
	setup) shift; cmd_setup "$@" ;;
	start) cmd_start ;;
	stop) cmd_stop ;;
	status) cmd_status ;;
	url) printf 'http://127.0.0.1:%s/\n' "$LAB_PORT" ;;
	*) die 'usage: dsh-lab.sh setup [--count N] | start | stop | status | url' ;;
esac
