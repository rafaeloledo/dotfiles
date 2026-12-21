"""Live read-only Arch Linux system & service auditor (zero sudo required)."""

from __future__ import annotations

import datetime
import grp
import os
import platform
import pwd
import shutil
import socket
import subprocess
from dataclasses import dataclass, field
from pathlib import Path

from .manifest import FlatpakApp, FlatpakRemote, Manifest, ServiceSpec


@dataclass(frozen=True)
class PackageStatus:
    name: str
    group: str
    origin: str  # declared: "repo" | "aur"
    installed: bool
    version: str | None
    actual_origin: str  # "repo" | "aur" | "none"
    explicit: bool


@dataclass(frozen=True)
class UntrackedPackage:
    name: str
    origin: str  # "repo" | "aur"
    version: str
    ignored: bool


@dataclass(frozen=True)
class ServiceStatus:
    spec: ServiceSpec
    unit_exists: bool
    enabled_state: str  # enabled | disabled | static | masked | missing | unknown
    active_state: str  # active | inactive | failed | missing | unknown
    package_installed: bool | None
    status: str  # ok | drift | optional_off | missing_pkg

    @property
    def is_required(self) -> bool:
        return self.spec.policy == "required"


@dataclass(frozen=True)
class FlatpakRemoteStatus:
    spec: FlatpakRemote
    present: bool


@dataclass(frozen=True)
class FlatpakAppStatus:
    spec: FlatpakApp
    installed: bool


@dataclass(frozen=True)
class SystemCheckStatus:
    check_id: str
    category: str
    label: str
    expected: str
    actual: str
    status: str  # ok | drift | optional
    detail: str
    action_kind: str
    action_payload: dict[str, object] = field(default_factory=dict)


@dataclass
class AuditReport:
    manifest: Manifest
    timestamp: str
    hostname: str
    kernel: str
    user: str
    home: Path
    aur_helper: str
    aur_helper_installed: bool
    packages: list[PackageStatus]
    untracked: list[UntrackedPackage]
    services: list[ServiceStatus]
    flatpak_remotes: list[FlatpakRemoteStatus]
    flatpak_apps: list[FlatpakAppStatus]
    system_checks: list[SystemCheckStatus]

    @property
    def repo_packages(self) -> list[PackageStatus]:
        return [p for p in self.packages if p.origin == "repo"]

    @property
    def aur_packages(self) -> list[PackageStatus]:
        return [p for p in self.packages if p.origin == "aur"]

    @property
    def missing_packages(self) -> list[PackageStatus]:
        return [p for p in self.packages if not p.installed]

    @property
    def required_services(self) -> list[ServiceStatus]:
        return [s for s in self.services if s.is_required]

    @property
    def drifted_services(self) -> list[ServiceStatus]:
        return [s for s in self.services if s.status in ("drift", "missing_pkg")]

    @property
    def missing_flatpaks(self) -> list[FlatpakAppStatus]:
        return [a for a in self.flatpak_apps if not a.installed]

    @property
    def drifted_system_checks(self) -> list[SystemCheckStatus]:
        return [c for c in self.system_checks if c.status == "drift"]

    @property
    def visible_untracked(self) -> list[UntrackedPackage]:
        return [u for u in self.untracked if not u.ignored]

    @property
    def summary_counts(self) -> dict[str, tuple[int, int]]:
        repo_ok = sum(1 for p in self.repo_packages if p.installed)
        aur_ok = sum(1 for p in self.aur_packages if p.installed)
        sys_svc = [s for s in self.required_services if s.spec.scope == "system"]
        usr_svc = [s for s in self.required_services if s.spec.scope == "user"]
        sys_svc_ok = sum(1 for s in sys_svc if s.status == "ok")
        usr_svc_ok = sum(1 for s in usr_svc if s.status == "ok")
        fp_ok = sum(1 for r in self.flatpak_remotes if r.present) + sum(
            1 for a in self.flatpak_apps if a.installed
        )
        fp_tot = len(self.flatpak_remotes) + len(self.flatpak_apps)
        req_checks = [c for c in self.system_checks if c.status != "optional"]
        chk_ok = sum(1 for c in req_checks if c.status == "ok")
        return {
            "repo": (repo_ok, len(self.repo_packages)),
            "aur": (aur_ok, len(self.aur_packages)),
            "sys_svc": (sys_svc_ok, len(sys_svc)),
            "usr_svc": (usr_svc_ok, len(usr_svc)),
            "flatpak": (fp_ok, fp_tot),
            "system": (chk_ok, len(req_checks)),
        }

    @property
    def overall_sync_pct(self) -> float:
        counts = self.summary_counts
        done = sum(v[0] for v in counts.values())
        total = sum(v[1] for v in counts.values())
        return 100.0 if total == 0 else (done / total) * 100.0

    @property
    def total_drift_items(self) -> int:
        return (
            len(self.missing_packages)
            + len(self.drifted_services)
            + sum(1 for r in self.flatpak_remotes if not r.present)
            + len(self.missing_flatpaks)
            + len(self.drifted_system_checks)
        )

    def to_dict(self) -> dict[str, object]:
        counts = self.summary_counts
        return {
            "timestamp": self.timestamp,
            "hostname": self.hostname,
            "kernel": self.kernel,
            "user": self.user,
            "profile": self.manifest.profile,
            "aur_helper": self.aur_helper,
            "aur_helper_installed": self.aur_helper_installed,
            "overall_sync_pct": round(self.overall_sync_pct, 2),
            "total_drift_items": self.total_drift_items,
            "summary": {k: {"synced": v[0], "total": v[1]} for k, v in counts.items()},
            "missing_packages": [
                {"name": p.name, "group": p.group, "origin": p.origin}
                for p in self.missing_packages
            ],
            "services": [
                {
                    "unit": s.spec.unit,
                    "scope": s.spec.scope,
                    "policy": s.spec.policy,
                    "enabled": s.enabled_state,
                    "active": s.active_state,
                    "status": s.status,
                }
                for s in self.services
            ],
            "system_checks": [
                {
                    "id": c.check_id,
                    "label": c.label,
                    "expected": c.expected,
                    "actual": c.actual,
                    "status": c.status,
                    "detail": c.detail,
                }
                for c in self.system_checks
            ],
            "untracked_explicit": {
                "repo": [u.name for u in self.visible_untracked if u.origin == "repo"],
                "aur": [u.name for u in self.visible_untracked if u.origin == "aur"],
            },
        }


def _run_out(cmd: list[str]) -> tuple[int, str]:
    try:
        proc = subprocess.run(
            cmd,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
            timeout=10,
            check=False,
        )
        return proc.returncode, proc.stdout
    except (FileNotFoundError, subprocess.TimeoutExpired):
        return 127, ""


def _resolve_real_user() -> tuple[str, Path]:
    user = os.environ.get("SUDO_USER") or os.environ.get("USER")
    if not user:
        user = pwd.getpwuid(os.getuid()).pw_name
    try:
        pw = pwd.getpwnam(user)
        return user, Path(pw.pw_dir)
    except KeyError:
        return user, Path.home()


def _probe_pacman() -> tuple[dict[str, str], set[str], set[str], set[str]]:
    versions: dict[str, str] = {}
    rc, out = _run_out(["pacman", "-Q"])
    if rc == 0:
        for line in out.splitlines():
            parts = line.split(None, 1)
            if len(parts) == 2:
                versions[parts[0]] = parts[1]

    _, foreign_out = _run_out(["pacman", "-Qqm"])
    foreign = set(foreign_out.splitlines())

    _, exp_native_out = _run_out(["pacman", "-Qqen"])
    exp_native = set(exp_native_out.splitlines())

    _, exp_foreign_out = _run_out(["pacman", "-Qqem"])
    exp_foreign = set(exp_foreign_out.splitlines())

    return versions, foreign, exp_native, exp_foreign


def _probe_unit_files(scope: str) -> dict[str, str]:
    cmd = ["systemctl", "list-unit-files", "--no-pager", "--no-legend"]
    if scope == "user":
        cmd.insert(1, "--user")
    rc, out = _run_out(cmd)
    units: dict[str, str] = {}
    if rc != 0:
        return units
    for line in out.splitlines():
        parts = line.split()
        if len(parts) >= 2:
            units[parts[0]] = parts[1]
    return units


def _probe_active_states(scope: str, unit_names: list[str]) -> dict[str, str]:
    if not unit_names:
        return {}
    cmd = ["systemctl", "is-active", *unit_names]
    if scope == "user":
        cmd.insert(1, "--user")
    _, out = _run_out(cmd)
    lines = out.splitlines()
    result: dict[str, str] = {}
    for idx, unit in enumerate(unit_names):
        result[unit] = lines[idx].strip() if idx < len(lines) else "unknown"
    return result


def _probe_flatpak() -> tuple[set[str], set[str]]:
    if not shutil.which("flatpak"):
        return set(), set()
    _, rem_out = _run_out(["flatpak", "remotes", "--columns=name"])
    remotes = {line.strip() for line in rem_out.splitlines() if line.strip()}
    _, app_out = _run_out(["flatpak", "list", "--app", "--columns=application"])
    apps = {line.strip() for line in app_out.splitlines() if line.strip()}
    return remotes, apps


def _probe_timedatectl() -> tuple[str, bool | None]:
    rc, out = _run_out(["timedatectl", "show", "--property=Timezone", "--property=LocalRTC"])
    tz = "unknown"
    local_rtc: bool | None = None
    if rc == 0:
        for line in out.splitlines():
            if line.startswith("Timezone="):
                tz = line.split("=", 1)[1].strip()
            elif line.startswith("LocalRTC="):
                val = line.split("=", 1)[1].strip().lower()
                local_rtc = val == "yes"
    return tz, local_rtc


def _probe_loaded_modules() -> set[str]:
    mods: set[str] = set()
    try:
        for line in Path("/proc/modules").read_text(encoding="utf-8").splitlines():
            name = line.split(None, 1)[0]
            mods.add(name)
            mods.add(name.replace("_", "-"))
    except OSError:
        pass
    return mods


def _probe_persistent_modules() -> set[str]:
    mods: set[str] = set()
    mod_dir = Path("/etc/modules-load.d")
    if not mod_dir.is_dir():
        return mods
    for conf in mod_dir.glob("*.conf"):
        try:
            for line in conf.read_text(encoding="utf-8").splitlines():
                stripped = line.strip()
                if stripped and not stripped.startswith("#"):
                    mods.add(stripped)
                    mods.add(stripped.replace("_", "-"))
        except OSError:
            continue
    return mods


_DEFAULT_BROWSER_MIMES = (
    "x-scheme-handler/http",
    "x-scheme-handler/https",
    "text/html",
    "x-scheme-handler/about",
    "x-scheme-handler/unknown",
)


def _probe_default_browser(expected: str, home: Path) -> tuple[bool, str]:
    if not shutil.which("xdg-settings") or not shutil.which("xdg-mime"):
        return False, "xdg-utils not installed"

    env = os.environ.copy()
    if str(home) != env.get("HOME"):
        env["HOME"] = str(home)

    def _run_xdg(cmd: list[str]) -> tuple[int, str]:
        try:
            proc = subprocess.run(
                cmd,
                stdout=subprocess.PIPE,
                stderr=subprocess.DEVNULL,
                text=True,
                timeout=10,
                check=False,
                env=env,
            )
            return proc.returncode, proc.stdout.strip()
        except (FileNotFoundError, subprocess.TimeoutExpired):
            return 127, ""

    chk_rc, chk_out = _run_xdg(["xdg-settings", "check", "default-web-browser", expected])
    _, get_out = _run_xdg(["xdg-settings", "get", "default-web-browser"])
    mime_vals = {
        mime: _run_xdg(["xdg-mime", "query", "default", mime])[1]
        for mime in _DEFAULT_BROWSER_MIMES
    }

    mismatches = {m: (v or "unset") for m, v in mime_vals.items() if v != expected}
    if chk_rc == 0 and chk_out == "yes" and not mismatches:
        return True, expected

    distinct_vals = {v for v in mime_vals.values() if v}
    if not distinct_vals:
        return False, "unset"
    if len(distinct_vals) == 1 and len(mismatches) == len(_DEFAULT_BROWSER_MIMES):
        return False, next(iter(distinct_vals))
    if mismatches:
        summary = ", ".join(f"{m}={v}" for m, v in mismatches.items())
        return False, f"partial ({summary})" if get_out == expected else summary
    return False, f"{get_out or 'unset'} (xdg-settings check={chk_out or 'no'})"


def _expand_user_path(raw: str, home: Path) -> Path:
    if raw == "~":
        return home
    if raw.startswith("~/"):
        return home / raw[2:]
    return Path(raw)


def run_audit(manifest: Manifest) -> AuditReport:
    user, home = _resolve_real_user()
    versions, foreign, exp_native, exp_foreign = _probe_pacman()
    explicit_all = exp_native | exp_foreign

    # 1. Declared packages
    pkg_statuses: list[PackageStatus] = []
    for spec in manifest.all_packages:
        installed = spec.name in versions
        actual_origin = (
            "aur" if spec.name in foreign else ("repo" if installed else "none")
        )
        pkg_statuses.append(
            PackageStatus(
                name=spec.name,
                group=spec.group,
                origin=spec.origin,
                installed=installed,
                version=versions.get(spec.name),
                actual_origin=actual_origin,
                explicit=spec.name in explicit_all,
            )
        )

    # 2. Untracked explicit packages
    declared_set = manifest.package_names
    untracked: list[UntrackedPackage] = []
    for pkg in sorted(exp_native - declared_set):
        untracked.append(
            UntrackedPackage(
                name=pkg,
                origin="repo",
                version=versions.get(pkg, ""),
                ignored=pkg in manifest.ignore_extra_packages,
            )
        )
    for pkg in sorted(exp_foreign - declared_set):
        untracked.append(
            UntrackedPackage(
                name=pkg,
                origin="aur",
                version=versions.get(pkg, ""),
                ignored=pkg in manifest.ignore_extra_packages,
            )
        )

    # 3. Systemd services (system + user)
    sys_units = _probe_unit_files("system")
    usr_units = _probe_unit_files("user")
    sys_specs = [s for s in manifest.services if s.scope == "system"]
    usr_specs = [s for s in manifest.services if s.scope == "user"]
    sys_active = _probe_active_states("system", [s.unit for s in sys_specs])
    usr_active = _probe_active_states("user", [s.unit for s in usr_specs])

    svc_statuses: list[ServiceStatus] = []
    for spec in manifest.services:
        unit_map = sys_units if spec.scope == "system" else usr_units
        act_map = sys_active if spec.scope == "system" else usr_active
        unit_exists = spec.unit in unit_map
        enabled_state = unit_map.get(spec.unit, "missing")
        active_state = act_map.get(spec.unit, "missing") if unit_exists else "missing"
        pkg_installed = (spec.package in versions) if spec.package else None

        is_ok_enabled = enabled_state in ("enabled", "static", "enabled-runtime")
        is_ok_active = active_state == "active"

        if pkg_installed is False:
            status = "missing_pkg" if spec.policy == "required" else "optional_off"
        elif is_ok_enabled and is_ok_active:
            status = "ok"
        elif spec.policy == "optional":
            status = "optional_off"
        else:
            status = "drift"

        svc_statuses.append(
            ServiceStatus(
                spec=spec,
                unit_exists=unit_exists,
                enabled_state=enabled_state,
                active_state=active_state,
                package_installed=pkg_installed,
                status=status,
            )
        )

    # 4. Flatpak
    fp_rem_set, fp_app_set = _probe_flatpak()
    fp_remotes = [
        FlatpakRemoteStatus(spec=r, present=(r.name in fp_rem_set))
        for r in manifest.flatpak_remotes
    ]
    fp_apps = [
        FlatpakAppStatus(spec=a, installed=(a.app_id in fp_app_set))
        for a in manifest.flatpak_apps
    ]

    # 5. System invariants
    sys_checks: list[SystemCheckStatus] = []
    sys_spec = manifest.system

    # AUR helper check
    aur_ok = shutil.which(manifest.aur_helper) is not None
    sys_checks.append(
        SystemCheckStatus(
            check_id="aur_helper",
            category="toolchain",
            label=f"AUR helper ({manifest.aur_helper})",
            expected=manifest.aur_helper,
            actual=shutil.which(manifest.aur_helper) or "not installed",
            status="ok" if aur_ok else "drift",
            detail="Required to build/install AUR packages",
            action_kind="aur_helper",
            action_payload={"helper": manifest.aur_helper},
        )
    )

    # Timezone & Local RTC
    cur_tz, cur_rtc = _probe_timedatectl()
    if sys_spec.timezone:
        sys_checks.append(
            SystemCheckStatus(
                check_id="timezone",
                category="clock",
                label="System timezone",
                expected=sys_spec.timezone,
                actual=cur_tz,
                status="ok" if cur_tz == sys_spec.timezone else "drift",
                detail="timedatectl set-timezone",
                action_kind="timezone",
                action_payload={"timezone": sys_spec.timezone},
            )
        )
    if sys_spec.local_rtc is not None:
        exp_rtc = "yes" if sys_spec.local_rtc else "no"
        act_rtc = "unknown" if cur_rtc is None else ("yes" if cur_rtc else "no")
        sys_checks.append(
            SystemCheckStatus(
                check_id="local_rtc",
                category="clock",
                label="RTC in local TZ (dual-boot)",
                expected=exp_rtc,
                actual=act_rtc,
                status="ok" if cur_rtc == sys_spec.local_rtc else "drift",
                detail="Prevents clock drift with Windows dual-boot",
                action_kind="local_rtc",
                action_payload={"local_rtc": sys_spec.local_rtc},
            )
        )

    # Login shell
    if sys_spec.shell:
        try:
            cur_shell = pwd.getpwnam(user).pw_shell
        except KeyError:
            cur_shell = os.environ.get("SHELL", "unknown")
        sys_checks.append(
            SystemCheckStatus(
                check_id="shell",
                category="identity",
                label=f"Login shell ({user})",
                expected=sys_spec.shell,
                actual=cur_shell,
                status="ok" if cur_shell == sys_spec.shell else "drift",
                detail="Default interactive shell via chsh",
                action_kind="shell",
                action_payload={"shell": sys_spec.shell, "user": user},
            )
        )

    # Default web browser (xdg-settings + HTTP/HTTPS/HTML/about/unknown MIME handlers)
    if sys_spec.default_browser:
        browser_ok, browser_actual = _probe_default_browser(sys_spec.default_browser, home)
        sys_checks.append(
            SystemCheckStatus(
                check_id="default_browser",
                category="desktop",
                label="Default web browser",
                expected=sys_spec.default_browser,
                actual=browser_actual,
                status="ok" if browser_ok else "drift",
                detail="xdg-settings default-web-browser & xdg-mime handlers",
                action_kind="default_browser",
                action_payload={
                    "browser": sys_spec.default_browser,
                    "mimes": list(_DEFAULT_BROWSER_MIMES),
                },
            )
        )

    # User groups
    user_groups: set[str] = set()
    existing_groups = {g.gr_name for g in grp.getgrall()}
    try:
        pw_entry = pwd.getpwnam(user)
        user_groups.add(grp.getgrgid(pw_entry.pw_gid).gr_name)
        for g in grp.getgrall():
            if user in g.gr_mem:
                user_groups.add(g.gr_name)
    except KeyError:
        pass

    for gname in sys_spec.groups:
        in_grp = gname in user_groups
        if in_grp:
            actual = "member"
        elif gname in existing_groups:
            actual = "not a member"
        else:
            actual = "group missing"
        sys_checks.append(
            SystemCheckStatus(
                check_id=f"group:{gname}",
                category="identity",
                label=f"Group membership: {gname}",
                expected=f"{user} in {gname}",
                actual=actual,
                status="ok" if in_grp else "drift",
                detail=f"usermod -aG {gname} {user}",
                action_kind="group",
                action_payload={"group": gname, "user": user},
            )
        )

    # Kernel modules (loaded + persistent across reboots)
    loaded_mods = _probe_loaded_modules()
    persist_mods = _probe_persistent_modules()
    for mod in sys_spec.kernel_modules:
        is_loaded = mod in loaded_mods or mod.replace("-", "_") in loaded_mods
        is_persist = mod in persist_mods or mod.replace("-", "_") in persist_mods
        state_bits = []
        state_bits.append("loaded" if is_loaded else "unloaded")
        state_bits.append("persistent" if is_persist else "volatile")
        ok = is_loaded and is_persist
        sys_checks.append(
            SystemCheckStatus(
                check_id=f"kmod:{mod}",
                category="kernel",
                label=f"Kernel module: {mod}",
                expected="loaded + /etc/modules-load.d",
                actual=", ".join(state_bits),
                status="ok" if ok else "drift",
                detail=f"modprobe {mod} & /etc/modules-load.d/{mod}.conf",
                action_kind="kernel_module",
                action_payload={"module": mod},
            )
        )

    # Symlinks
    for sym in sys_spec.symlinks:
        src = _expand_user_path(sym.source, home).resolve()
        tgt = _expand_user_path(sym.target, home)
        if tgt.is_symlink():
            raw_link = Path(os.readlink(tgt))
            resolved_link = (
                (tgt.parent / raw_link).resolve()
                if not raw_link.is_absolute()
                else raw_link.resolve()
            )
            exists = tgt.exists()
            ok = exists and resolved_link == src
            if ok:
                actual = f"-> {src}"
            elif not exists:
                actual = f"BROKEN -> {raw_link}"
            else:
                actual = f"-> {raw_link}"
        elif tgt.exists():
            ok = False
            actual = "regular file (not symlink)"
        else:
            ok = False
            actual = "missing"

        status = "ok" if ok else ("optional" if sym.policy == "optional" else "drift")
        sys_checks.append(
            SystemCheckStatus(
                check_id=f"symlink:{sym.target}",
                category="symlinks",
                label=sym.description or sym.target,
                expected=f"{tgt} -> {src}",
                actual=actual,
                status=status,
                detail=f"{'sudo ' if sym.use_sudo else ''}ln -nfs {src} {tgt}",
                action_kind="symlink",
                action_payload={
                    "source": str(src),
                    "target": str(tgt),
                    "use_sudo": sym.use_sudo,
                },
            )
        )

    # Mise check (only active if config.toml exists)
    if sys_spec.run_mise_install:
        mise_cfg = home / ".config" / "mise" / "config.toml"
        has_mise = shutil.which("mise") is not None
        if mise_cfg.exists():
            actual = "config present" if has_mise else "mise not installed"
            st = "ok" if has_mise else "drift"
        else:
            actual = "no ~/.config/mise/config.toml (skipped)"
            st = "optional"
        sys_checks.append(
            SystemCheckStatus(
                check_id="hook:mise",
                category="hooks",
                label="Mise toolchains",
                expected="mise install (if config.toml present)",
                actual=actual,
                status=st,
                detail="Installs runtimes declared in ~/.config/mise/config.toml",
                action_kind="mise",
                action_payload={"config_exists": mise_cfg.exists()},
            )
        )

    return AuditReport(
        manifest=manifest,
        timestamp=datetime.datetime.now().strftime("%Y-%m-%d %H:%M:%S"),
        hostname=socket.gethostname(),
        kernel=platform.release(),
        user=user,
        home=home,
        aur_helper=manifest.aur_helper,
        aur_helper_installed=aur_ok,
        packages=pkg_statuses,
        untracked=untracked,
        services=svc_statuses,
        flatpak_remotes=fp_remotes,
        flatpak_apps=fp_apps,
        system_checks=sys_checks,
    )
