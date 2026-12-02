#!/usr/bin/env python3
"""Strict local checks with disposable data; not an end-to-end passkey login test."""
from __future__ import annotations

import argparse
from http.client import HTTPConnection, HTTPException, HTTPResponse
import io
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import uuid
from urllib.parse import parse_qs, urlsplit

from staging_env import prepare

BASE = Path(__file__).absolute().parent.parent
CADDY = "docker.io/library/caddy:2.11.9@sha256:0c2243efcf437ab7f7a978f1027fcf0d4f9be8a75df27b1b3fbc5dbe0ffa8cf0"
CHECKS: list[str] = []


class CheckFailure(RuntimeError):
    pass


def check(label: str, result: bool) -> None:
    if not result:
        raise CheckFailure(label)
    CHECKS.append(label)
    print("PASS:", label, flush=True)


def run(args: list[str], timeout: int = 30, required: bool = True) -> subprocess.CompletedProcess:
    result = subprocess.run(args, capture_output=True, text=True, timeout=timeout, check=False)
    if required and result.returncode != 0:
        # Deliberately do not dump container logs, environment or arbitrary stderr.
        raise CheckFailure(f"{args[0]} command failed (exit {result.returncode}); raw diagnostics withheld")
    return result


def http(port: int, path: str = "/", method: str = "GET", headers: dict | None = None):
    connection = HTTPConnection("127.0.0.1", port, timeout=4)
    request_headers = {"Host": f"localhost:{port}"}
    request_headers.update(headers or {})
    try:
        connection.request(method, path, headers=request_headers)
        response = connection.getresponse()
        return response.status, dict((k.lower(), v) for k, v in response.getheaders()), response.read().decode("utf-8", errors="replace")
    finally:
        connection.close()


def original_containers() -> dict[str, str]:
    output = run(["docker", "ps", "-a", "--format", "{{.ID}} {{.Names}}"])
    return dict(line.split(" ", 1) for line in output.stdout.splitlines() if line)


def wait_http(port: int, path: str, expected: int, seconds: int = 15) -> None:
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        try:
            if http(port, path)[0] == expected:
                return
        except (OSError, HTTPException):
            pass
        time.sleep(0.3)
    raise CheckFailure(f"local endpoint {port} did not become ready")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, help="summary-only report path inside this workspace")
    args = parser.parse_args()
    if args.output:
        output = args.output.absolute()
        if output.parent.resolve() != (BASE / "docs").resolve() or output.suffix != ".txt" or output.is_symlink():
            parser.error("report must be a nonsymlink .txt file in the docs directory")
        if output.exists() and (not output.is_file() or output.stat().st_nlink != 1):
            parser.error("report must be a regular file without hard links")
    else:
        output = None
    temp_parent = BASE / ".tmp"
    temp_parent.mkdir(mode=0o700, exist_ok=True)
    if temp_parent.is_symlink():
        raise SystemExit("Unsafe temporary parent")
    root = Path(tempfile.mkdtemp(prefix="verify-", dir=temp_parent))
    project = "dsh-passkey-check-" + uuid.uuid4().hex[:12]
    resources_created = False
    failure = None
    cleanup_ok = True
    before = None
    serve_before = None
    ds_before = None
    compose_base = ["docker", "compose", "--ansi", "never", "--project-name", project,
                    "--project-directory", str(root), "-f", str(root / "compose.staging.yaml"),
                    "-f", str(root / "routing-test.override.yaml")]

    def compose(*parts, timeout=30, required=True):
        return run(compose_base + list(parts), timeout=timeout, required=required)

    def mock(service, port, path="/", method="GET", headers=None):
        # Probe inside the isolated test network, without publishing host ports.
        public_ports = {"caddy": 18080, "routing-test": 18082, "pocket-id": 14111, "oauth2-proxy": 4180}
        request_headers = {"Host": f"localhost:{public_ports[service]}", "Connection": "close", "Content-Length": "0"}
        request_headers.update(headers or {})
        request = f"{method} {path} HTTP/1.1\r\n" + "".join(f"{k}: {v}\r\n" for k, v in request_headers.items()) + "\r\n"
        process = subprocess.Popen(compose_base + ["exec", "-T", "caddy", "busybox", "nc", "-w", "5", service, str(port)],
                                   stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        done = threading.Event()
        received = {}
        def receive():
            try:
                class Pipe:
                    def makefile(self, *_args):
                        return process.stdout
                response = HTTPResponse(Pipe())
                response.begin()
                body = b"" if response.status == 101 else response.read()
                received["result"] = (response.status, {k.lower(): v for k, v in response.getheaders()}, body.decode("utf-8", errors="replace"))
            except Exception:
                received["error"] = True
            finally:
                done.set()
        try:
            # Keep stdin open while receiving: immediate EOF cancels BusyBox nc's
            # connection and can produce a false Caddy HTTP 499 during proxying.
            process.stdin.write(request.encode())
            process.stdin.flush()
            reader = threading.Thread(target=receive, daemon=True)
            reader.start()
            if not done.wait(10) or "result" not in received:
                raise CheckFailure(f"private HTTP probe failed for {service}; raw output withheld")
            return received["result"]
        finally:
            try:
                process.stdin.close()
            except (OSError, BrokenPipeError):
                pass
            try:
                process.wait(timeout=6)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=3)

    try:
        # A fresh private directory for each run: existing .env files/DBs are not read or used.
        for directory in ("pocket-id", "oauth2-proxy", "caddy", "data", "data/pocket-id"):
            (root / directory).mkdir(mode=0o700, parents=True, exist_ok=True)
        for relative in (
            "compose.staging.yaml", "pocket-id/pocket-id.env.example", "oauth2-proxy/oauth2-proxy.env.example",
            "oauth2-proxy/allowed-users.staging.txt", "caddy/Caddyfile.staging", "caddy/upstream.Caddyfile", "caddy/dsh-routes.caddy",
        ):
            source = BASE / relative
            if source.is_symlink():
                raise CheckFailure("refusing symlink configuration source")
            shutil.copyfile(source, root / relative)
        prepare(root)
        # Explicit MOCK-ONLY routing fixture: authentication intentionally absent, no real DSH.
        (root / "caddy/Caddyfile.routing-test").write_text(
            "{\n admin off\n auto_https off\n persist_config off\n}\n"
            "import /etc/caddy/dsh-routes.caddy\n:8080 {\n route {\n import dsh-routes\n }\n}\n"
        )
        (root / "routing-test.override.yaml").write_text(
            "services:\n  routing-test:\n"
            f"    image: {CADDY}\n"
            "    pull_policy: never\n    user: '1000:1000'\n    read_only: true\n"
            "    cap_drop: [ALL]\n    security_opt: ['no-new-privileges:true']\n"
            "    restart: 'no'\n    networks: [isolated]\n"
            "    profiles: [routing-test]\n"
            "    command: [caddy, run, --config, /etc/caddy/Caddyfile, --adapter, caddyfile]\n"
            "    volumes:\n      - ./caddy/Caddyfile.routing-test:/etc/caddy/Caddyfile:ro\n"
            "      - ./caddy/dsh-routes.caddy:/etc/caddy/dsh-routes.caddy:ro\n"
            "    environment:\n      DSH_WEB_UPSTREAM: http://upstream-echo:8081\n"
            "      DSH_AGENT_UPSTREAM: http://upstream-echo:8082\n"
        )
        before = original_containers()
        serve_before = run(["tailscale", "serve", "status", "--json"]).stdout
        ds_before = [http(port, method="HEAD")[0] for port in (3080, 3081)]
        check("baseline DSH rejects unauthenticated requests", ds_before == [401, 401])
        for port in (14111, 18080, 18082):
            with socket.socket() as probe:
                probe.bind(("127.0.0.1", port))
        check("test ports initially free", True)
        configuration = json.loads(compose("config", "--format", "json").stdout)
        for service in configuration["services"].values():
            check("static: isolated, nonprivileged image " + service["image"].split("@", 1)[0],
                  "@sha256:" in service["image"] and service.get("network_mode") != "host"
                  and service.get("read_only") is True and service.get("cap_drop") == ["ALL"]
                  and service.get("user") == "1000:1000" and not service.get("ports"))
            for port in service.get("ports", []):
                check("static: published port is loopback TCP", port.get("host_ip") == "127.0.0.1" and port.get("protocol") == "tcp")
        check("static: test network has no external connectivity", configuration["networks"]["isolated"]["internal"] is True)
        # Validate Caddy with actual exit status, network disabled, and pinned binary.
        for filename in ("Caddyfile.staging", "upstream.Caddyfile"):
            run(["docker", "run", "--rm", "--network", "none", "--user", "1000:1000", "--read-only",
                 "--cap-drop", "ALL", "--security-opt", "no-new-privileges:true",
                 "--tmpfs", "/tmp:rw,noexec,nosuid,size=32m",
                 "-v", f"{root / 'caddy'}:/etc/caddy:ro", "-e", "DSH_WEB_UPSTREAM=http://upstream-echo:8081",
                 "-e", "DSH_AGENT_UPSTREAM=http://upstream-echo:8082", CADDY,
                 "caddy", "validate", "--config", "/etc/caddy/" + filename, "--adapter", "caddyfile"])
            check("Caddy validates: " + filename, True)
        resources_created = True  # ownership is this unpredictable project ID, even after failed up
        compose("--profile", "routing-test", "up", "-d", "--wait", "--wait-timeout", "60", timeout=85)
        check("Pocket ID ready inside the private network", mock("pocket-id", 1411, "/.well-known/openid-configuration")[0] == 200)
        deadline = time.monotonic() + 20
        last_code = 0
        while time.monotonic() < deadline:
            try:
                last_code = mock("caddy", 8080, "/")[0]
                if last_code == 302:
                    break
            except CheckFailure:
                last_code = 0
            time.sleep(0.4)
        check(f"gate ready inside the private network (HTTP {last_code})", last_code == 302)
        discovery = json.loads(mock("pocket-id", 1411, "/.well-known/openid-configuration")[2])
        check("OIDC issuer equals public localhost URL", discovery.get("issuer") == "http://localhost:14111")
        check("OIDC authorization endpoint equals configured URL", discovery.get("authorization_endpoint") == "http://localhost:14111/authorize")
        check("OIDC token endpoint equals configured private URL", discovery.get("token_endpoint") == "http://pocket-id:1411/api/oidc/token")
        check("OIDC JWKS endpoint equals configured private URL", discovery.get("jwks_uri") == "http://pocket-id:1411/.well-known/jwks.json")
        for path, method in (("/", "GET"), ("/agent/", "GET"), ("/api", "GET"), ("/agent/api", "POST")):
            code, headers, body = mock("caddy", 8080, path, method)
            check(f"unauthenticated {method} {path} is blocked before upstream", code == 302 and "backend=" not in body)
        code, headers, body = mock("caddy", 8080, "/api", headers={"Connection": "Upgrade", "Upgrade": "websocket", "Sec-WebSocket-Version": "13", "Sec-WebSocket-Key": "dGVzdC1vbmx5LWZpeHR1cmU="})
        check("unauthenticated WebSocket handshake is blocked", code == 302 and code != 101 and "backend=" not in body)
        check("forged auth headers cannot authenticate", mock("caddy", 8080, "/", headers={"X-Auth-Request-User": "fake", "X-Auth-Request-Email": "owner@example.invalid"})[0] == 302)
        check("invalid cookie cannot authenticate", mock("caddy", 8080, "/", headers={"Cookie": "dsh-passkey-staging=not-a-session"})[0] == 302)
        check("unexpected Host rejected", mock("caddy", 8080, "/", headers={"Host": "attacker.invalid"})[0] == 400)
        check("spoofed forwarded HTTPS host cannot alter fixed return authority",
              "attacker.invalid" not in mock("caddy", 8080, "/", headers={"X-Forwarded-Host": "attacker.invalid", "X-Forwarded-Proto": "https"})[1].get("location", ""))
        code, headers, _ = mock("caddy", 8080, "/oauth2/start?rd=http://localhost:18080/")
        location = urlsplit(headers.get("location", ""))
        query = parse_qs(location.query)
        check("login initiation uses expected IdP and callback", code == 302 and location.netloc == "localhost:14111" and location.path == "/authorize" and query.get("redirect_uri") == ["http://localhost:18080/oauth2/callback"])
        check("login initiation uses S256 PKCE", query.get("code_challenge_method") == ["S256"] and bool(query.get("code_challenge")))
        # Routing-only positives do not claim authenticated OIDC/passkey success.
        for path, expected in (("/", "backend=web"), ("/agent/", "backend=agent"), ("/agent/api?probe=1", "uri=/api?probe=1"), ("/agentx", "backend=web")):
            code, _, body = mock("routing-test", 8080, path)
            check("MOCK routing only: " + path, code == 200 and expected in body and "host=localhost:18082" in body)
        check("MOCK launch query survives /agent canonicalization", mock("routing-test", 8080, "/agent?token=TEST-ONLY")[1].get("location") == "/agent/?token=TEST-ONLY")
        # Auth provider outage must close the gate, not bypass it.
        compose("stop", "-t", "3", "oauth2-proxy")
        code, _, body = mock("caddy", 8080, "/agent/api")
        check("auth proxy outage fails closed", code in (502, 503) and "backend=" not in body)
    except Exception as error:
        failure = str(error).splitlines()[0] if isinstance(error, CheckFailure) else f"unexpected {type(error).__name__}; raw details withheld"
        print("FAIL:", failure, flush=True)
    except KeyboardInterrupt:
        failure = "verification interrupted"
        print("FAIL:", failure, flush=True)
    finally:
        if resources_created:
            try:
                result = compose("--profile", "routing-test", "down", "--timeout", "5", timeout=45, required=False)
                cleanup_ok = result.returncode == 0
                remaining = run(["docker", "ps", "-a", "--filter", f"label=com.docker.compose.project={project}", "--format", "{{.ID}}"], required=False)
                cleanup_ok = cleanup_ok and not remaining.stdout.strip()
                if before is not None:
                    check("existing container IDs/names unchanged after cleanup", original_containers() == before)
                if serve_before is not None:
                    check("Tailscale Serve mapping unchanged", run(["tailscale", "serve", "status", "--json"]).stdout == serve_before)
                if ds_before is not None:
                    check("DSH responses unchanged after cleanup", [http(p, method="HEAD")[0] for p in (3080, 3081)] == ds_before)
                check("this run's containers removed", cleanup_ok)
            except Exception as error:
                cleanup_ok = False
                failure = failure or (str(error).splitlines()[0] if isinstance(error, CheckFailure) else f"cleanup failed: {type(error).__name__}")
        # Delete only this uniquely created, verified workspace fixture directory.
        if cleanup_ok and root.resolve().parent == temp_parent.resolve() and root.name.startswith("verify-") and not root.is_symlink():
            shutil.rmtree(root.resolve())
        else:
            print("Fixture preserved for recovery; no unverified deletion attempted.")
        summary = (
            "LOCAL PREPARATION CHECKS; NOT AN ACTUAL PASSKEY LOGIN\n"
            + "\n".join("PASS: " + label for label in CHECKS)
            + f"\nResult: {len(CHECKS)} checks passed; failed={bool(failure)}; cleanup={cleanup_ok}\n"
            + ("Failure: " + failure + "\n" if failure else "")
            + "Unverified: actual user/passkey/OIDC callback; authenticated DSH; TLS/cert renewal; LAN/phone/PWA; authenticated streaming and WebSocket.\n"
        )
        if output:
            # Summary contains no credentials, cookies, callback codes, state or raw logs.
            if output.parent.resolve().is_relative_to(BASE.resolve()) and not output.is_symlink():
                with output.open("w", encoding="utf-8") as stream:
                    stream.write(summary)
                output.chmod(0o600)
        print(f"Summary: PASS={len(CHECKS)} FAIL={int(bool(failure))}; test resources removed={cleanup_ok}")
    return 1 if failure or not cleanup_ok else 0


if __name__ == "__main__":
    raise SystemExit(main())
