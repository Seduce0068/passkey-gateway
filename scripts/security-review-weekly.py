#!/usr/bin/env python3
"""Weekly security review for serpent.pp.ua and the local DSH stack.

Read-only. Writes a Markdown report under ~/.local/share/security-review/weekly/.
Exit code 1 if any FAIL, 0 otherwise (WARN is allowed).
"""
from __future__ import annotations

import json
import re
import socket
import subprocess
import sys
import time
import urllib.error
import urllib.request
from datetime import datetime, timedelta, timezone
from pathlib import Path

# Prefer IPv4 in getaddrinfo so urllib does not stall on broken IPv6 SYN paths
_ORIG_GETADDRINFO = socket.getaddrinfo


def _ipv4_first_getaddrinfo(*args, **kwargs):
    res = _ORIG_GETADDRINFO(*args, **kwargs)
    return sorted(res, key=lambda item: 0 if item[0] == socket.AF_INET else 1)


socket.getaddrinfo = _ipv4_first_getaddrinfo

ROOT = Path.home() / "document/deepseek-harness/default-workspace/passkey-gateway"
OUT_DIR = Path.home() / ".local/share/security-review/weekly"
TOKEN_PATH = Path.home() / ".config/cloudflare/api-token"

HOSTS = [
    "app.serpent.pp.ua",
    "code.serpent.pp.ua",
    "ha.serpent.pp.ua",
    "ha-api.serpent.pp.ua",
    "id.serpent.pp.ua",
    "search.serpent.pp.ua",
    "ssh.serpent.pp.ua",
    "jarvis-mcp.serpent.pp.ua",
    "jarvis-gw.serpent.pp.ua",
    "mcp.serpent.pp.ua",
    "memory-gw.serpent.pp.ua",
    "memory-mcp.serpent.pp.ua",
    "muse-relay.serpent.pp.ua",
    "pc-bridge.serpent.pp.ua",
    "pc-gw.serpent.pp.ua",
]
HUMAN_HOSTS = {
    "app.serpent.pp.ua",
    "code.serpent.pp.ua",
    "ha.serpent.pp.ua",
    "id.serpent.pp.ua",
    "search.serpent.pp.ua",
}
EXPECTED = {
    "app.serpent.pp.ua": 302,
    "mcp.serpent.pp.ua": 404,
    "memory-mcp.serpent.pp.ua": 404,
    "ha-api.serpent.pp.ua": 403,
    "id.serpent.pp.ua": 200,
}

results: list[tuple[str, str, str]] = []  # (check, status, detail)


def add(check: str, status: str, detail: str) -> None:
    results.append((check, status, detail))


def run(cmd: list[str], timeout: int = 30, input_text: str | None = None):
    return subprocess.run(
        cmd,
        input=input_text,
        capture_output=True,
        text=True,
        timeout=timeout,
    )


def curl_code(url: str, ua: str | None = None, method: str = "GET") -> str:
    cmd = ["curl", "-4", "-q", "--noproxy", "*", "-s", "-o", "/dev/null", "-w", "%{http_code}", "--max-time", "10"]
    if ua is not None:
        cmd += ["-A", ua]
    if method != "GET":
        cmd += ["-X", method]
    cmd.append(url)
    code = "000"
    for attempt in range(2):
        try:
            code = run(cmd, timeout=15).stdout.strip() or "000"
        except Exception:
            code = "000"
        if code != "000" and not code.startswith("5"):
            return code
        if attempt == 0:
            time.sleep(2)
    return code


def check_health() -> None:
    try:
        p = run(["bash", str(ROOT / "scripts/health-report.sh")], timeout=180)
        text = p.stdout + p.stderr
        m = re.search(r"SUMMARY:\s*warn=(\d+)\s+fail=(\d+)", text)
        if m:
            warn, fail = int(m.group(1)), int(m.group(2))
            status = "FAIL" if fail else ("WARN" if warn else "OK")
            add("daily health report", status, f"warn={warn} fail={fail}")
        else:
            add("daily health report", "WARN", f"summary not found (rc={p.returncode})")
    except Exception as exc:
        add("daily health report", "FAIL", type(exc).__name__)


def check_config_audit() -> None:
    log = ROOT / "docs/config-audit.log"
    if not log.exists():
        add("config audit", "WARN", "log missing")
        return
    age_h = (datetime.now().timestamp() - log.stat().st_mtime) / 3600
    text = log.read_text(errors="replace")
    m = re.findall(r"== 結果: ([^\n]+) ==", text)
    result = m[-1].strip() if m else "unknown"
    status = "OK" if result.startswith("OK") else "WARN"
    add("config audit", status, f"{result} (log {age_h:.1f}h old)")
    if age_h > 48:
        add("config audit freshness", "WARN", f"{age_h:.1f}h old")


def check_backup() -> None:
    log = ROOT / "docs/backup-offsite.log"
    if not log.exists():
        add("offsite backup", "WARN", "log missing")
        return
    last = None
    for line in log.read_text(errors="replace").splitlines():
        if " OK: " in line:
            last = line
    if not last:
        add("offsite backup", "WARN", "no OK entry")
        return
    m = re.match(r"(\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\+\d{2}:\d{2})", last)
    if not m:
        add("offsite backup", "WARN", "timestamp not parsed")
        return
    ts = datetime.fromisoformat(m.group(1))
    age_h = (datetime.now(ts.tzinfo) - ts).total_seconds() / 3600
    status = "OK" if age_h <= 48 else ("WARN" if age_h <= 72 else "FAIL")
    add("offsite backup", status, f"last OK {age_h:.1f}h ago")


def cert_days(host: str) -> tuple[int | None, str]:
    try:
        p = run(
            ["openssl", "s_client", "-4", "-connect", f"{host}:443", "-servername", host],
            timeout=20,
            input_text="",
        )
        blob = p.stdout + p.stderr
        q = subprocess.run(
            ["openssl", "x509", "-noout", "-enddate"],
            input=blob,
            capture_output=True,
            text=True,
            timeout=10,
        )
        m = re.search(r"notAfter=(.+)", q.stdout)
        if not m:
            return None, "notAfter not found"
        end = datetime.strptime(m.group(1).strip(), "%b %d %H:%M:%S %Y %Z").replace(tzinfo=timezone.utc)
        return int((end - datetime.now(timezone.utc)).total_seconds() / 86400), end.isoformat()
    except Exception as exc:
        return None, type(exc).__name__


def tls11_rejected(host: str) -> tuple[bool | None, str]:
    try:
        p = run(
            [
                "openssl",
                "s_client",
                "-4",
                "-connect",
                f"{host}:443",
                "-servername",
                host,
                "-tls1_1",
                "-cipher",
                "DEFAULT@SECLEVEL=0",
            ],
            timeout=20,
            input_text="",
        )
        out = p.stdout + p.stderr
        if "Cipher is (NONE)" in out or "alert" in out or "no protocols available" in out:
            return True, "rejected"
        return False, "accepted"
    except Exception as exc:
        return None, type(exc).__name__


def check_tls() -> None:
    for host in HOSTS:
        days, detail = cert_days(host)
        if days is None:
            add(f"cert {host}", "WARN", detail)
        else:
            status = "OK" if days > 30 else ("WARN" if days > 7 else "FAIL")
            add(f"cert {host}", status, f"{days}d left ({detail})")
    for host in HOSTS:
        rejected, detail = tls11_rejected(host)
        if rejected is None:
            add(f"tls1.1 {host}", "WARN", detail)
        else:
            add(f"tls1.1 {host}", "OK" if rejected else "FAIL", detail)


def cf_api(path: str) -> dict:
    token = TOKEN_PATH.read_text().strip()
    req = urllib.request.Request("https://api.cloudflare.com/client/v4" + path)
    req.add_header("Authorization", f"Bearer {token}")
    with urllib.request.urlopen(req, timeout=20) as resp:
        return json.loads(resp.read() or b"{}")


def check_waf() -> None:
    if not TOKEN_PATH.exists():
        add("waf events", "WARN", "Cloudflare token missing")
        return
    try:
        zone = cf_api("/zones?name=serpent.pp.ua")["result"][0]["id"]
        token = TOKEN_PATH.read_text().strip()
        now = datetime.now(timezone.utc)
        start = (now - timedelta(days=7)).strftime("%Y-%m-%dT%H:%M:%SZ")
        end = now.strftime("%Y-%m-%dT%H:%M:%SZ")
        query = f'''{{
          viewer {{ zones(filter: {{zoneTag: "{zone}"}}) {{
            firewallEventsAdaptive(
              filter: {{datetime_geq: "{start}", datetime_leq: "{end}"}}
              limit: 100
              orderBy: [datetime_DESC]
            ) {{ action source ruleId clientRequestHTTPHost datetime }}
          }} }}
        }}'''
        req = urllib.request.Request(
            "https://api.cloudflare.com/client/v4/graphql",
            data=json.dumps({"query": query}).encode(),
            method="POST",
        )
        req.add_header("Authorization", f"Bearer {token}")
        req.add_header("Content-Type", "application/json")
        with urllib.request.urlopen(req, timeout=30) as resp:
            data = json.loads(resp.read() or b"{}")
        events = data["data"]["viewer"]["zones"][0]["firewallEventsAdaptive"]
        add("waf events (7d)", "OK", f"{len(events)} events")
        for ev in events:
            host = ev.get("clientRequestHTTPHost", "")
            action = ev.get("action", "")
            source = ev.get("source", "")
            if action == "block" and host in HUMAN_HOSTS:
                add("waf human block", "WARN", f"{host} source={source} rule={ev.get('ruleId')}")
            if action == "block" and source == "bic" and host not in HUMAN_HOSTS:
                add("waf machine BIC block", "WARN", f"{host} rule={ev.get('ruleId')}")
    except Exception as exc:
        add("waf events", "WARN", type(exc).__name__)


def check_bic_skip() -> None:
    code_root = curl_code("https://memory-mcp.serpent.pp.ua/", ua="")
    code_mcp = curl_code("https://memory-mcp.serpent.pp.ua/mcp", ua="", method="POST")
    code_app = curl_code("https://app.serpent.pp.ua/", ua="Mozilla/5.0")
    add("bic skip memory-mcp /", "OK" if code_root == "404" else "FAIL", code_root)
    add("bic skip memory-mcp /mcp", "OK" if code_mcp in ("401", "403") else "FAIL", code_mcp)
    add("bic skip app", "OK" if code_app == "302" else "FAIL", code_app)


def check_services() -> None:
    for host, expected in EXPECTED.items():
        code = curl_code(f"https://{host}/", ua="Mozilla/5.0")
        add(f"service {host}", "OK" if code == str(expected) else "FAIL", f"{code} (expected {expected})")


def write_report() -> Path:
    now = datetime.now().astimezone()
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    path = OUT_DIR / f"{now.strftime('%Y-%m-%d')}.md"
    fails = sum(1 for _, s, _ in results if s == "FAIL")
    warns = sum(1 for _, s, _ in results if s == "WARN")
    oks = sum(1 for _, s, _ in results if s == "OK")
    lines = [
        f"# Weekly security review {now.strftime('%Y-%m-%d')}",
        "",
        f"Generated: {now.isoformat()}",
        "",
        "## Summary",
        "",
        f"- OK: {oks}",
        f"- WARN: {warns}",
        f"- FAIL: {fails}",
        "",
        "## Checks",
        "",
        "| Check | Result | Detail |",
        "| --- | --- | --- |",
    ]
    for check, status, detail in results:
        lines.append(f"| {check} | {status} | {detail.replace('|', '\\|')} |")
    lines.append("")
    path.write_text("\n".join(lines))
    return path


def main() -> int:
    check_health()
    check_config_audit()
    check_backup()
    check_tls()
    check_waf()
    check_bic_skip()
    check_services()
    path = write_report()
    fails = sum(1 for _, s, _ in results if s == "FAIL")
    warns = sum(1 for _, s, _ in results if s == "WARN")
    print(f"report: {path}")
    print(f"summary: OK={len(results)-fails-warns} WARN={warns} FAIL={fails}")
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
