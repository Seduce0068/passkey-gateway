#!/usr/bin/env python3
"""Read-only Google Cloud audit.

Collects project metadata, IAM, enabled services, service accounts and key
metadata, Cloud Asset Inventory, billing, logging, monitoring, and selected
service resources. It never creates, updates, deletes, enables, disables, or
exports credentials.

Usage:
    python3 scripts/gcp-readonly-audit.py
    python3 scripts/gcp-readonly-audit.py --project my-project
    python3 scripts/gcp-readonly-audit.py --out /tmp/gcp-audit

Output:
    <out>/report.md
    <out>/summary.json
    <out>/raw/<project>/<command>.json
"""
from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
from collections import Counter
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

GCLOUD = "gcloud"
DEFAULT_OUT = Path.home() / ".local/share/gcp-audit"

# Exact read-only command prefixes. Anything else is rejected before execution.
READ_ONLY = (
    ("version",),
    ("config", "get-value"),
    ("projects", "list"),
    ("projects", "describe"),
    ("projects", "get-iam-policy"),
    ("organizations", "list"),
    ("organizations", "get-iam-policy"),
    ("resource-manager", "folders", "list"),
    ("resource-manager", "folders", "get-iam-policy"),
    ("billing", "accounts", "list"),
    ("billing", "projects", "describe"),
    ("services", "list"),
    ("services", "api-keys", "list"),
    ("iam", "service-accounts", "list"),
    ("iam", "service-accounts", "get-iam-policy"),
    ("iam", "service-accounts", "keys", "list"),
    ("asset", "search-all-resources"),
    ("asset", "search-all-iam-policies"),
    ("logging", "sinks", "list"),
    ("logging", "metrics", "list"),
    ("monitoring", "policies", "list"),
    ("monitoring", "uptime", "list-configs"),
    ("monitoring", "dashboards", "list"),
    ("compute", "project-info", "describe"),
    ("compute", "firewall-rules", "list"),
    ("storage", "buckets", "list"),
    ("storage", "buckets", "get-iam-policy"),
    ("secrets", "list"),
    ("run", "services", "list"),
    ("container", "clusters", "list"),
    ("sql", "instances", "list"),
    ("pubsub", "topics", "list"),
    ("pubsub", "subscriptions", "list"),
    ("dns", "managed-zones", "list"),
    ("artifacts", "repositories", "list"),
    ("functions", "list"),
    ("kms", "keyrings", "list"),
)

SENSITIVE_PORTS = {
    22, 23, 3389, 3306, 5432, 6379, 27017, 9200, 11211, 2375, 2376, 5984,
}
PUBLIC_MEMBERS = {"allUsers", "allAuthenticatedUsers"}
HIGH_RISK_ROLES = {"roles/owner", "roles/editor"}


def now_iso() -> str:
    return datetime.now(timezone.utc).astimezone().isoformat(timespec="seconds")


def age_days(rfc3339: str | None) -> int | None:
    if not rfc3339:
        return None
    try:
        t = datetime.fromisoformat(rfc3339.replace("Z", "+00:00"))
    except ValueError:
        return None
    return (datetime.now(timezone.utc) - t).days


def ensure_read_only(args: list[str]) -> None:
    for prefix in READ_ONLY:
        if tuple(args[: len(prefix)]) == prefix:
            return
    raise ValueError(f"refusing non-read-only command: {' '.join(args)}")


def run_readonly(args: list[str], timeout: int = 180) -> tuple[bool, Any, str]:
    ensure_read_only(args)
    env = os.environ.copy()
    env["CLOUDSDK_CORE_DISABLE_PROMPTS"] = "1"
    cmd = [GCLOUD, *args, "--quiet", "--format=json"]
    try:
        p = subprocess.run(
            cmd,
            capture_output=True,
            text=True,
            timeout=timeout,
            env=env,
        )
    except subprocess.TimeoutExpired:
        return False, None, "timeout"
    except Exception as exc:  # noqa: BLE001 - report, do not abort the audit
        return False, None, type(exc).__name__
    if p.returncode != 0:
        detail = (p.stderr or p.stdout).strip().splitlines()
        return False, None, detail[-1][:300] if detail else f"exit {p.returncode}"
    text = (p.stdout or "").strip()
    if not text:
        return True, [], ""
    try:
        return True, json.loads(text), ""
    except json.JSONDecodeError:
        return True, text, ""


def slug(text: str) -> str:
    return re.sub(r"[^A-Za-z0-9_.-]+", "_", text).strip("_")[:120]


class Audit:
    def __init__(self, out: Path, projects: list[str] | None = None):
        self.out = out
        self.out.mkdir(parents=True, exist_ok=True)
        os.chmod(self.out, 0o700)
        self.raw = out / "raw"
        self.raw.mkdir(exist_ok=True)
        os.chmod(self.raw, 0o700)
        self.projects_filter = set(projects or [])
        self.errors: list[dict[str, str]] = []
        self.findings: list[dict[str, str]] = []
        self.data: dict[str, Any] = {}

    def write_raw(self, project: str, name: str, value: Any) -> None:
        dirname = "_global" if project == "_global" else slug(project)
        d = self.raw / dirname
        d.mkdir(parents=True, exist_ok=True)
        path = d / f"{slug(name)}.json"
        path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        os.chmod(path, 0o600)

    def capture(self, project: str, name: str, args: list[str], timeout: int = 180) -> Any:
        ok, data, err = run_readonly(args, timeout=timeout)
        if ok:
            self.write_raw(project, name, data)
            return data
        self.errors.append({"project": project or "_global", "command": name, "error": err})
        return None

    def finding(self, severity: str, project: str, title: str, detail: str) -> None:
        self.findings.append(
            {"severity": severity, "project": project, "title": title, "detail": detail}
        )

    def audit_iam(self, project: str, policy: Any) -> None:
        if not isinstance(policy, dict):
            return
        bindings = policy.get("bindings") or []
        for binding in bindings:
            role = binding.get("role", "")
            members = binding.get("members") or []
            for member in members:
                if member in PUBLIC_MEMBERS:
                    self.finding(
                        "high",
                        project,
                        "public IAM member",
                        f"{member} has {role}",
                    )
                if member.startswith("serviceAccount:") and role in HIGH_RISK_ROLES:
                    self.finding(
                        "high",
                        project,
                        "over-privileged service account",
                        f"{member} has {role}",
                    )

    def audit_asset_iam(self, project: str, policies: Any) -> None:
        if not isinstance(policies, list):
            return
        for item in policies:
            policy = item.get("policy") or {}
            resource = item.get("resource", item.get("name", ""))
            for binding in policy.get("bindings") or []:
                role = binding.get("role", "")
                for member in binding.get("members") or []:
                    if member in PUBLIC_MEMBERS:
                        self.finding(
                            "high",
                            project,
                            "public resource IAM",
                            f"{resource} grants {role} to {member}",
                        )
                    if member.startswith("serviceAccount:") and role in HIGH_RISK_ROLES:
                        self.finding(
                            "high",
                            project,
                            "over-privileged resource service account",
                            f"{resource}: {member} has {role}",
                        )

    def audit_service_accounts(self, project: str, accounts: Any) -> dict[str, Any]:
        details: dict[str, Any] = {}
        if not isinstance(accounts, list):
            return details
        for sa in accounts:
            email = sa.get("email")
            if not email:
                continue
            keys = self.capture(
                project,
                f"sa_keys_{email}",
                ["iam", "service-accounts", "keys", "list", "--iam-account", email, "--project", project],
            )
            sa_policy = self.capture(
                project,
                f"sa_iam_{email}",
                ["iam", "service-accounts", "get-iam-policy", email, "--project", project],
            )
            details[email] = {"keys": keys or [], "iam": sa_policy}
            self.audit_iam(project, sa_policy)
            if not isinstance(keys, list):
                continue
            user_keys = [k for k in keys if k.get("keyType") == "USER_MANAGED"]
            for key in user_keys:
                days = age_days(key.get("validAfterTime"))
                if days is not None and days > 90:
                    self.finding(
                        "medium" if days <= 365 else "high",
                        project,
                        "old service-account key",
                        f"{email} key {key.get('name', '')} is {days} days old",
                    )
        return details

    def audit_api_keys(self, project: str, keys: Any) -> None:
        if not isinstance(keys, list):
            return
        for key in keys:
            name = key.get("name", "")
            display = key.get("displayName", name)
            restrictions = key.get("restrictions") or {}
            targets = restrictions.get("apiTargets") or []
            server = (restrictions.get("serverKeyRestrictions") or {}).get("allowedIps") or []
            browser = (restrictions.get("browserKeyRestrictions") or {}).get("allowedReferrers") or []
            if not targets and not server and not browser:
                self.finding(
                    "high",
                    project,
                    "unrestricted API key",
                    f"{display}: no API targets, IPs, or referrers",
                )
            elif not targets:
                self.finding(
                    "medium",
                    project,
                    "API key without API target restriction",
                    f"{display}: any enabled API can be called",
                )
            days = age_days(key.get("createTime"))
            if days is not None and days > 365:
                self.finding("low", project, "old API key", f"{display}: {days} days old")

    def audit_firewall(self, project: str, rules: Any) -> None:
        if not isinstance(rules, list):
            return
        for rule in rules:
            if rule.get("disabled"):
                continue
            ranges = set(rule.get("sourceRanges") or [])
            if not ({"0.0.0.0/0", "::/0"} & ranges):
                continue
            allowed = rule.get("allowed") or []
            ports: set[int] = set()
            all_ports = False
            for entry in allowed:
                port_list = entry.get("ports") or []
                if not port_list:
                    all_ports = True
                for item in port_list:
                    if isinstance(item, str) and item.isdigit():
                        ports.add(int(item))
                    elif isinstance(item, str) and "-" in item:
                        a, b = item.split("-", 1)
                        if a.isdigit() and b.isdigit():
                            ports.update(range(int(a), int(b) + 1))
            hit = sorted(ports & SENSITIVE_PORTS)
            if hit or all_ports:
                self.finding(
                    "high",
                    project,
                    "internet-exposed firewall rule",
                    f"{rule.get('name')} allows {'all ports' if all_ports else hit} from 0.0.0.0/0",
                )

    def audit_buckets(self, project: str, buckets: Any) -> None:
        if not isinstance(buckets, list):
            return
        for bucket in buckets:
            name = bucket.get("name") or bucket.get("id")
            if not name:
                continue
            iam = self.capture(
                project,
                f"bucket_iam_{name}",
                ["storage", "buckets", "get-iam-policy", f"gs://{name}", "--project", project],
            )
            if isinstance(iam, dict):
                for binding in iam.get("bindings") or []:
                    for member in binding.get("members") or []:
                        if member in PUBLIC_MEMBERS:
                            self.finding(
                                "high",
                                project,
                                "public bucket",
                                f"gs://{name} grants {binding.get('role')} to {member}",
                            )
            iam_config = bucket.get("iamConfiguration") or {}
            ubla = (iam_config.get("uniformBucketLevelAccess") or {}).get("enabled")
            if ubla is False:
                self.finding("low", project, "bucket without uniform access", f"gs://{name}")

    def audit_logging(self, project: str, sinks: Any, policies: Any) -> None:
        if isinstance(sinks, list):
            for sink in sinks:
                if sink.get("disabled"):
                    self.finding("medium", project, "disabled logging sink", sink.get("name", ""))
        if isinstance(policies, list):
            for policy in policies:
                if policy.get("enabled") is False:
                    self.finding("medium", project, "disabled alert policy", policy.get("displayName", policy.get("name", "")))

    def run(self) -> None:
        self.data["generated_at"] = now_iso()
        self.data["gcloud_version"] = self.capture("_global", "gcloud_version", ["version"])
        self.data["account"] = self.capture("_global", "account", ["config", "get-value", "account"])
        self.data["organizations"] = self.capture("_global", "organizations", ["organizations", "list"])
        org_details = {}
        for org in self.data.get("organizations") or []:
            name = org.get("name", "")
            oid = name.rsplit("/", 1)[-1]
            if not oid:
                continue
            policy = self.capture("_global", f"org_iam_{oid}", ["organizations", "get-iam-policy", oid])
            self.audit_iam(f"org:{oid}", policy)
            folders = self.capture("_global", f"folders_{oid}", ["resource-manager", "folders", "list", "--organization", oid])
            folder_details = {}
            for folder in folders or []:
                fname = folder.get("name", "")
                fid = fname.rsplit("/", 1)[-1]
                if not fid:
                    continue
                fpolicy = self.capture("_global", f"folder_iam_{fid}", ["resource-manager", "folders", "get-iam-policy", fid])
                self.audit_iam(f"folder:{fid}", fpolicy)
                folder_details[fid] = {"folder": folder, "iam": fpolicy}
            org_details[oid] = {"organization": org, "iam": policy, "folders": folder_details}
        self.data["organization_details"] = org_details
        self.data["billing_accounts"] = self.capture("_global", "billing_accounts", ["billing", "accounts", "list"])
        projects = self.capture("_global", "projects", ["projects", "list"])
        if not isinstance(projects, list):
            projects = []
        if self.projects_filter:
            projects = [p for p in projects if p.get("projectId") in self.projects_filter]
        self.data["projects"] = projects

        for project in projects:
            pid = project.get("projectId")
            if not pid:
                continue
            info: dict[str, Any] = {"project": project}
            info["describe"] = self.capture(pid, "describe", ["projects", "describe", pid])
            info["iam"] = self.capture(pid, "iam", ["projects", "get-iam-policy", pid])
            self.audit_iam(pid, info["iam"])

            services = self.capture(pid, "services", ["services", "list", "--enabled", "--project", pid])
            enabled = set()
            if isinstance(services, list):
                enabled = {s.get("config", {}).get("name") for s in services if s.get("config", {}).get("name")}
            info["services"] = services
            info["enabled_services"] = sorted(enabled)

            accounts = self.capture(pid, "service_accounts", ["iam", "service-accounts", "list", "--project", pid])
            info["service_accounts"] = accounts
            info["sa_key_info"] = self.audit_service_accounts(pid, accounts)

            api_keys = self.capture(pid, "api_keys", ["services", "api-keys", "list", "--project", pid])
            info["api_keys"] = api_keys
            self.audit_api_keys(pid, api_keys)

            billing = self.capture(pid, "billing", ["billing", "projects", "describe", pid])
            info["billing"] = billing
            if isinstance(billing, dict) and billing.get("billingEnabled") is False:
                self.finding("low", pid, "billing disabled", pid)

            # Cloud Asset Inventory can work even when the service is not listed
            # in the project's enabled-services output, so always try it.
            info["assets"] = self.capture(
                pid,
                "assets",
                ["asset", "search-all-resources", f"--scope=projects/{pid}"],
                timeout=300,
            )
            info["iam_policies"] = self.capture(
                pid,
                "iam_policies",
                ["asset", "search-all-iam-policies", f"--scope=projects/{pid}"],
                timeout=300,
            )
            self.audit_asset_iam(pid, info.get("iam_policies"))
            asset_keys = [
                a for a in (info.get("assets") or [])
                if a.get("assetType") == "apikeys.googleapis.com/Key"
            ]
            if len(asset_keys) > len(info.get("api_keys") or []):
                self.finding(
                    "medium",
                    pid,
                    "API key restrictions not audited",
                    f"{len(asset_keys)} key(s) in asset inventory; API Keys API is disabled or unreadable",
                )

            if "logging.googleapis.com" in enabled:
                info["logging_sinks"] = self.capture(pid, "logging_sinks", ["logging", "sinks", "list", "--project", pid])
                info["logging_metrics"] = self.capture(pid, "logging_metrics", ["logging", "metrics", "list", "--project", pid])
            else:
                info["logging_sinks"] = None
                info["logging_metrics"] = None

            if "monitoring.googleapis.com" in enabled:
                info["alert_policies"] = self.capture(pid, "alert_policies", ["monitoring", "policies", "list", "--project", pid])
                info["uptime_checks"] = self.capture(pid, "uptime_checks", ["monitoring", "uptime", "list-configs", "--project", pid])
                info["dashboards"] = self.capture(pid, "dashboards", ["monitoring", "dashboards", "list", "--project", pid])
            else:
                info["alert_policies"] = None
                info["uptime_checks"] = None
                info["dashboards"] = None

            self.audit_logging(pid, info.get("logging_sinks"), info.get("alert_policies"))

            if "compute.googleapis.com" in enabled:
                info["compute_project"] = self.capture(pid, "compute_project", ["compute", "project-info", "describe", "--project", pid])
                info["firewall_rules"] = self.capture(pid, "firewall_rules", ["compute", "firewall-rules", "list", "--project", pid])
                self.audit_firewall(pid, info.get("firewall_rules"))
            else:
                info["compute_project"] = None
                info["firewall_rules"] = None

            if "storage.googleapis.com" in enabled or "storage-api.googleapis.com" in enabled:
                info["buckets"] = self.capture(pid, "buckets", ["storage", "buckets", "list", "--project", pid])
                self.audit_buckets(pid, info.get("buckets"))
            else:
                info["buckets"] = None

            for key, api, args in (
                ("run_services", "run.googleapis.com", ["run", "services", "list", "--project", pid]),
                ("gke_clusters", "container.googleapis.com", ["container", "clusters", "list", "--project", pid]),
                ("sql_instances", "sqladmin.googleapis.com", ["sql", "instances", "list", "--project", pid]),
                ("pubsub_topics", "pubsub.googleapis.com", ["pubsub", "topics", "list", "--project", pid]),
                ("pubsub_subscriptions", "pubsub.googleapis.com", ["pubsub", "subscriptions", "list", "--project", pid]),
                ("dns_zones", "dns.googleapis.com", ["dns", "managed-zones", "list", "--project", pid]),
                ("artifact_repos", "artifactregistry.googleapis.com", ["artifacts", "repositories", "list", "--project", pid]),
                ("functions", "cloudfunctions.googleapis.com", ["functions", "list", "--project", pid]),
                ("secrets", "secretmanager.googleapis.com", ["secrets", "list", "--project", pid]),
            ):
                info[key] = self.capture(pid, key, args) if api in enabled else None

            if "bigquery.googleapis.com" in enabled:
                info["bigquery_datasets"] = self.capture_bq(pid)
            else:
                info["bigquery_datasets"] = None

            self.data.setdefault("project_data", {})[pid] = info

        self.write_report()

    def capture_bq(self, project: str) -> Any:
        try:
            p = subprocess.run(
                ["bq", "ls", f"--project_id={project}", "--format=json"],
                capture_output=True,
                text=True,
                timeout=120,
            )
        except Exception as exc:  # noqa: BLE001
            self.errors.append({"project": project, "command": "bigquery_datasets", "error": type(exc).__name__})
            return None
        if p.returncode != 0:
            detail = (p.stderr or p.stdout).strip().splitlines()
            self.errors.append({"project": project, "command": "bigquery_datasets", "error": detail[-1][:300] if detail else "bq failed"})
            return None
        try:
            data = json.loads(p.stdout or "[]")
        except json.JSONDecodeError:
            data = []
        self.write_raw(project, "bigquery_datasets", data)
        return data

    def write_report(self) -> None:
        projects = self.data.get("projects") or []
        project_data = self.data.get("project_data") or {}
        total_assets = 0
        asset_types: Counter[str] = Counter()
        for pid, info in project_data.items():
            assets = info.get("assets")
            if isinstance(assets, list):
                total_assets += len(assets)
                for asset in assets:
                    asset_types[asset.get("assetType", "unknown")] += 1
        severity_order = {"high": 0, "medium": 1, "low": 2}
        findings = sorted(self.findings, key=lambda x: (severity_order.get(x["severity"], 9), x["project"], x["title"]))
        summary = {
            "generated_at": self.data.get("generated_at"),
            "account": self.data.get("account"),
            "projects": len(projects),
            "assets": total_assets,
            "findings": Counter(f["severity"] for f in findings),
            "errors": len(self.errors),
        }
        (self.out / "summary.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        os.chmod(self.out / "summary.json", 0o600)

        lines: list[str] = [
            "# Google Cloud read-only audit",
            "",
            f"- Generated: {self.data.get('generated_at')}",
            f"- Account: `{self.data.get('account')}`",
            f"- Projects: {len(projects)}",
            f"- Assets (Cloud Asset Inventory): {total_assets}",
            f"- Findings: high={summary['findings'].get('high', 0)} "
            f"medium={summary['findings'].get('medium', 0)} low={summary['findings'].get('low', 0)}",
            f"- Command errors: {len(self.errors)}",
            "",
            "> This audit is read-only. It never creates, updates, deletes, enables, disables,",
            "> or exports credentials. Raw JSON is under `raw/`.",
            "",
        ]

        lines += ["## Findings", ""]
        if findings:
            lines += ["| Severity | Project | Finding | Detail |", "| --- | --- | --- | --- |"]
            for f in findings:
                lines.append(f"| {f['severity']} | `{f['project']}` | {f['title']} | {f['detail']} |")
        else:
            lines.append("- No findings.")
        lines.append("")

        lines += ["## Projects", ""]
        lines += ["| Project | Name | State | Assets | Enabled APIs | SAs | Findings |", "| --- | --- | --- | --- | --- | --- | --- |"]
        for p in projects:
            pid = p.get("projectId")
            info = project_data.get(pid, {})
            assets = info.get("assets")
            accounts = info.get("service_accounts")
            enabled = info.get("enabled_services") or []
            pfind = [f for f in findings if f["project"] == pid]
            lines.append(
                f"| `{pid}` | {p.get('name', '')} | {p.get('lifecycleState', '')} | "
                f"{len(assets) if isinstance(assets, list) else 'n/a'} | {len(enabled)} | "
                f"{len(accounts) if isinstance(accounts, list) else 'n/a'} | {len(pfind)} |"
            )
        lines.append("")

        lines += ["## Organizations and folders", ""]
        org_details = self.data.get("organization_details") or {}
        if org_details:
            lines += ["| Organization | Folders | IAM bindings |", "| --- | --- | --- |"]
            for oid, detail in org_details.items():
                org = detail.get("organization") or {}
                iam = detail.get("iam") or {}
                lines.append(
                    f"| `{oid}` {org.get('displayName', '')} | {len(detail.get('folders') or {})} | "
                    f"{len(iam.get('bindings') or []) if isinstance(iam, dict) else 'n/a'} |"
                )
        else:
            lines.append("- No accessible organizations.")
        lines.append("")

        lines += ["## API keys", ""]
        key_rows: list[str] = []
        for p in projects:
            pid = p.get("projectId")
            info = project_data.get(pid, {})
            for key in info.get("api_keys") or []:
                restrictions = key.get("restrictions") or {}
                targets = restrictions.get("apiTargets") or []
                ips = (restrictions.get("serverKeyRestrictions") or {}).get("allowedIps") or []
                refs = (restrictions.get("browserKeyRestrictions") or {}).get("allowedReferrers") or []
                key_rows.append(
                    f"| `{pid}` | {key.get('displayName', '')} | {key.get('createTime', '')[:10]} | "
                    f"{len(targets)} | {len(ips)} | {len(refs)} |"
                )
        if key_rows:
            lines += ["| Project | Name | Created | API targets | IPs | Referrers |", "| --- | --- | --- | --- | --- | --- |"]
            lines += key_rows
        else:
            lines.append("- No API keys.")
        lines.append("")

        lines += ["## Service accounts", ""]
        sa_rows: list[str] = []
        for p in projects:
            pid = p.get("projectId")
            info = project_data.get(pid, {})
            for email, detail in (info.get("sa_key_info") or {}).items():
                keys = detail.get("keys") or []
                user_keys = [k for k in keys if k.get("keyType") == "USER_MANAGED"]
                sa_rows.append(f"| `{pid}` | `{email}` | {len(keys)} | {len(user_keys)} |")
        if sa_rows:
            lines += ["| Project | Email | Keys | User-managed keys |", "| --- | --- | --- | --- |"]
            lines += sa_rows
        else:
            lines.append("- No service accounts.")
        lines.append("")

        lines += ["## Asset types", ""]
        if asset_types:
            lines += ["| Asset type | Count |", "| --- | --- |"]
            for name, count in asset_types.most_common(30):
                lines.append(f"| `{name}` | {count} |")
        else:
            lines.append("- No assets (Cloud Asset API disabled or no resources).")
        lines.append("")

        lines += ["## Per-project detail", ""]
        for p in projects:
            pid = p.get("projectId")
            info = project_data.get(pid, {})
            lines += [f"### `{pid}`", ""]
            lines.append(f"- State: {p.get('lifecycleState', 'unknown')}")
            lines.append(f"- Project number: {p.get('projectNumber', '')}")
            lines.append(f"- Parent: {json.dumps(p.get('parent', {}), ensure_ascii=False)}")
            lines.append(f"- Enabled APIs: {len(info.get('enabled_services') or [])}")
            lines.append(f"- Service accounts: {len(info.get('service_accounts') or [])}")
            lines.append(f"- API keys: {len(info.get('api_keys') or [])}")
            lines.append(f"- Resource IAM policies: {len(info.get('iam_policies') or [])}")
            lines.append(f"- Assets: {len(info.get('assets') or [])}")
            billing = info.get("billing")
            if isinstance(billing, dict):
                lines.append(f"- Billing enabled: {billing.get('billingEnabled')}")
            lines.append(f"- Buckets: {len(info.get('buckets') or [])}")
            lines.append(f"- Firewall rules: {len(info.get('firewall_rules') or [])}")
            lines.append(f"- Alert policies: {len(info.get('alert_policies') or [])}")
            lines.append(f"- Uptime checks: {len(info.get('uptime_checks') or [])}")
            lines.append(f"- Logging sinks: {len(info.get('logging_sinks') or [])}")
            pfind = [f for f in findings if f["project"] == pid]
            if pfind:
                lines.append("- Findings:")
                for f in pfind:
                    lines.append(f"  - {f['severity']}: {f['title']} — {f['detail']}")
            lines.append("")

        lines += ["## Errors", ""]
        if self.errors:
            lines += ["| Project | Command | Error |", "| --- | --- | --- |"]
            for e in self.errors:
                lines.append(f"| `{e['project']}` | `{e['command']}` | {e['error']} |")
        else:
            lines.append("- None.")
        lines.append("")

        (self.out / "report.md").write_text("\n".join(lines), encoding="utf-8")
        os.chmod(self.out / "report.md", 0o600)
        print(f"report: {self.out / 'report.md'}")
        print(f"summary: {self.out / 'summary.json'}")


def main() -> int:
    parser = argparse.ArgumentParser(description="Read-only Google Cloud audit")
    parser.add_argument("--project", action="append", default=[], help="limit to this project (repeatable)")
    parser.add_argument("--out", type=Path, default=None, help="output directory")
    args = parser.parse_args()
    out = args.out or (DEFAULT_OUT / datetime.now().strftime("%Y-%m-%d-%H%M%S"))
    audit = Audit(out, projects=args.project)
    audit.run()
    return 0


if __name__ == "__main__":
    sys.exit(main())
