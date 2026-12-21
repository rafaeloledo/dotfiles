"""Safe, privilege-separated, idempotent execution engine for Arch Linux."""

from __future__ import annotations

import grp
import os
import shutil
import subprocess
import tempfile
from dataclasses import dataclass
from pathlib import Path

from .audit import AuditReport, SystemCheckStatus
from .manifest import FlatpakApp, FlatpakRemote, ServiceSpec
from .theme import (
    C_AMBER,
    C_CYAN,
    C_FG,
    C_GOLD,
    C_GREEN,
    C_MUTED,
    C_RED,
    C_RESET,
    bold,
    rule,
)


@dataclass
class ActionResult:
    label: str
    ok: bool
    message: str


def _log_step(msg: str) -> None:
    print(f"  {C_CYAN}▸{C_RESET} {C_FG}{msg}{C_RESET}", flush=True)


def _log_ok(msg: str) -> None:
    print(f"  {C_GREEN}✓{C_RESET} {msg}", flush=True)


def _log_warn(msg: str) -> None:
    print(f"  {C_AMBER}!{C_RESET} {C_AMBER}{msg}{C_RESET}", flush=True)


def _log_err(msg: str) -> None:
    print(f"  {C_RED}✗{C_RESET} {C_RED}{msg}{C_RESET}", flush=True)


def _log_dry(cmd: list[str]) -> None:
    joined = " ".join(cmd)
    print(f"  {C_MUTED}[DRY-RUN]{C_RESET} {C_GOLD}{joined}{C_RESET}", flush=True)


def _run_cmd(cmd: list[str], *, dry_run: bool = False, input_text: str | None = None) -> int:
    if dry_run:
        _log_dry(cmd)
        return 0
    _log_step("$ " + " ".join(cmd))
    try:
        proc = subprocess.run(cmd, input=input_text, text=True if input_text is not None else False, check=False)
        return proc.returncode
    except FileNotFoundError:
        _log_err(f"Command not found: {cmd[0]}")
        return 127


def assert_not_root() -> bool:
    if os.geteuid() == 0:
        _log_err(
            "Do NOT run setup-archlinux directly as root! "
            "AUR helpers (yay) and user systemd units must run as your regular user; "
            "sudo is invoked automatically only for privileged operations."
        )
        return False
    return True


def bootstrap_aur_helper(helper: str, *, dry_run: bool = False) -> ActionResult:
    if shutil.which(helper):
        return ActionResult(f"AUR helper ({helper})", True, "already installed")
    if helper not in ("yay", "paru"):
        return ActionResult(
            f"AUR helper ({helper})",
            False,
            f"automatic bootstrap only supports yay/paru; install {helper} manually",
        )

    pkg_repo = f"https://aur.archlinux.org/{helper}-bin.git"
    _log_step(f"Bootstrapping {helper} from {pkg_repo}")
    rc = _run_cmd(["sudo", "pacman", "-S", "--needed", "--noconfirm", "base-devel", "git"], dry_run=dry_run)
    if rc != 0:
        return ActionResult(f"AUR helper ({helper})", False, "failed installing base-devel/git")

    if dry_run:
        _log_dry(["git", "clone", pkg_repo, f"/tmp/{helper}-bin"])
        _log_dry(["makepkg", "-si", "--noconfirm"])
        return ActionResult(f"AUR helper ({helper})", True, "dry-run")

    with tempfile.TemporaryDirectory(prefix=f"{helper}-bootstrap-") as tmpdir:
        clone_dir = Path(tmpdir) / f"{helper}-bin"
        if _run_cmd(["git", "clone", "--depth=1", pkg_repo, str(clone_dir)]) != 0:
            return ActionResult(f"AUR helper ({helper})", False, "git clone failed")
        proc = subprocess.run(["makepkg", "-si", "--noconfirm"], cwd=clone_dir, check=False)
        if proc.returncode != 0:
            return ActionResult(f"AUR helper ({helper})", False, "makepkg failed")

    return ActionResult(f"AUR helper ({helper})", True, "installed")


def install_packages(
    repo_pkgs: list[str],
    aur_pkgs: list[str],
    *,
    aur_helper: str = "yay",
    dry_run: bool = False,
    noconfirm: bool = False,
) -> list[ActionResult]:
    results: list[ActionResult] = []
    if not dry_run and not assert_not_root():
        return [ActionResult("packages", False, "running as root")]

    flags = ["--needed"]
    if noconfirm:
        flags.append("--noconfirm")

    # Stage 1: Official Arch repository packages via pacman
    if repo_pkgs:
        print(f"\n{bold(C_GOLD)}◈ STAGE 1 // OFFICIAL REPO PACKAGES ({len(repo_pkgs)}){C_RESET}")
        print(rule())
        cmd = ["sudo", "pacman", "-S", *flags, *repo_pkgs]
        rc = _run_cmd(cmd, dry_run=dry_run)
        if rc == 0:
            _log_ok(f"Installed {len(repo_pkgs)} official repo package(s)")
            results.append(ActionResult("repo packages", True, f"{len(repo_pkgs)} synced"))
        else:
            _log_err("Official repo batch install failed")
            results.append(ActionResult("repo packages", False, f"pacman exited {rc}"))

    # Stage 2: AUR packages via AUR helper (resilient per-package fallback on failure)
    if aur_pkgs:
        print(f"\n{bold(C_GOLD)}◈ STAGE 2 // AUR PACKAGES ({len(aur_pkgs)}){C_RESET}")
        print(rule())
        if not shutil.which(aur_helper) and not dry_run:
            boot = bootstrap_aur_helper(aur_helper, dry_run=dry_run)
            results.append(boot)
            if not boot.ok:
                return results

        cmd = [aur_helper, "-S", *flags, *aur_pkgs]
        rc = _run_cmd(cmd, dry_run=dry_run)
        if rc == 0:
            _log_ok(f"Installed {len(aur_pkgs)} AUR package(s)")
            results.append(ActionResult("aur packages", True, f"{len(aur_pkgs)} synced"))
        elif len(aur_pkgs) > 1 and not dry_run:
            _log_warn("AUR batch failed — retrying individually so healthy packages still install")
            failed: list[str] = []
            for pkg in aur_pkgs:
                prc = _run_cmd([aur_helper, "-S", *flags, pkg], dry_run=dry_run)
                if prc == 0:
                    _log_ok(f"AUR ok: {pkg}")
                else:
                    _log_err(f"AUR failed: {pkg}")
                    failed.append(pkg)
            if failed:
                results.append(ActionResult("aur packages", False, f"failed: {', '.join(failed)}"))
            else:
                results.append(ActionResult("aur packages", True, f"{len(aur_pkgs)} synced"))
        else:
            results.append(ActionResult("aur packages", False, f"{aur_helper} exited {rc}"))

    return results


def sync_service(
    spec: ServiceSpec,
    *,
    action: str = "enable",  # enable | disable | restart
    dry_run: bool = False,
) -> ActionResult:
    if not dry_run and not assert_not_root():
        return ActionResult(spec.unit, False, "running as root")

    base = ["sudo", "systemctl"] if spec.scope == "system" else ["systemctl", "--user"]
    if action == "enable":
        cmd = [*base, "enable", "--now", spec.unit]
    elif action == "disable":
        cmd = [*base, "disable", "--now", spec.unit]
    elif action == "restart":
        cmd = [*base, "restart", spec.unit]
    else:
        return ActionResult(spec.unit, False, f"unknown action {action}")

    rc = _run_cmd(cmd, dry_run=dry_run)
    if rc == 0:
        if spec.unit == "keyd.service" and action in ("enable", "restart"):
            _run_cmd(["sudo", "keyd", "reload"], dry_run=dry_run)
        _log_ok(f"{spec.scope}:{spec.unit} -> {action}")
        return ActionResult(spec.unit, True, action)
    _log_err(f"{spec.scope}:{spec.unit} failed ({action}, rc={rc})")
    return ActionResult(spec.unit, False, f"{action} failed (rc={rc})")


def sync_flatpak(
    remotes: list[FlatpakRemote],
    apps: list[FlatpakApp],
    *,
    dry_run: bool = False,
) -> list[ActionResult]:
    results: list[ActionResult] = []
    if not remotes and not apps:
        return results
    print(f"\n{bold(C_GOLD)}◈ FLATPAK REMOTES & APPS{C_RESET}")
    print(rule())
    for rem in remotes:
        rc = _run_cmd(
            ["flatpak", "remote-add", "--if-not-exists", rem.name, rem.url],
            dry_run=dry_run,
        )
        results.append(ActionResult(f"flatpak remote {rem.name}", rc == 0, "synced" if rc == 0 else f"rc={rc}"))
    for app in apps:
        rc = _run_cmd(["flatpak", "install", "-y", app.remote, app.app_id], dry_run=dry_run)
        results.append(ActionResult(f"flatpak {app.app_id}", rc == 0, "installed" if rc == 0 else f"rc={rc}"))
    return results


def apply_system_check(
    check: SystemCheckStatus,
    *,
    dry_run: bool = False,
) -> ActionResult:
    if not dry_run and not assert_not_root():
        return ActionResult(check.label, False, "running as root")

    kind = check.action_kind
    p = check.action_payload

    if kind == "aur_helper":
        return bootstrap_aur_helper(str(p["helper"]), dry_run=dry_run)

    if kind == "timezone":
        rc = _run_cmd(["sudo", "timedatectl", "set-timezone", str(p["timezone"])], dry_run=dry_run)
        return ActionResult(check.label, rc == 0, str(p["timezone"]) if rc == 0 else f"rc={rc}")

    if kind == "local_rtc":
        val = "1" if p["local_rtc"] else "0"
        rc = _run_cmd(["sudo", "timedatectl", "set-local-rtc", val], dry_run=dry_run)
        return ActionResult(check.label, rc == 0, f"local-rtc={val}" if rc == 0 else f"rc={rc}")

    if kind == "shell":
        rc = _run_cmd(["sudo", "chsh", "-s", str(p["shell"]), str(p["user"])], dry_run=dry_run)
        return ActionResult(check.label, rc == 0, str(p["shell"]) if rc == 0 else f"rc={rc}")

    if kind == "default_browser":
        browser = str(p["browser"])
        mimes = [str(m) for m in (p.get("mimes") or ())]
        if not dry_run and (not shutil.which("xdg-settings") or not shutil.which("xdg-mime")):
            _log_err("xdg-utils (xdg-settings / xdg-mime) is not installed")
            return ActionResult(check.label, False, "missing xdg-utils")
        rc = _run_cmd(["xdg-settings", "set", "default-web-browser", browser], dry_run=dry_run)
        if rc != 0:
            return ActionResult(check.label, False, f"xdg-settings rc={rc}")
        if mimes:
            mrc = _run_cmd(["xdg-mime", "default", browser, *mimes], dry_run=dry_run)
            if mrc != 0:
                return ActionResult(check.label, False, f"xdg-mime rc={mrc}")
        return ActionResult(check.label, True, browser)

    if kind == "group":
        group = str(p["group"])
        user = str(p["user"])
        if not dry_run:
            try:
                grp.getgrnam(group)
            except KeyError:
                _log_err(f"Group '{group}' does not exist in /etc/group — install its owning package first")
                return ActionResult(check.label, False, f"missing group '{group}'")
        rc = _run_cmd(["sudo", "usermod", "-aG", group, user], dry_run=dry_run)
        return ActionResult(check.label, rc == 0, f"+{group}" if rc == 0 else f"rc={rc}")

    if kind == "kernel_module":
        mod = str(p["module"])
        conf_path = f"/etc/modules-load.d/{mod}.conf"
        rc1 = _run_cmd(["sudo", "mkdir", "-p", "/etc/modules-load.d"], dry_run=dry_run)
        if dry_run:
            _log_dry(["sudo", "tee", conf_path, f"<<< '{mod}'"])
            rc2 = 0
        else:
            _log_step(f"Writing persistent module config {conf_path}")
            proc = subprocess.run(
                ["sudo", "tee", conf_path],
                input=f"{mod}\n",
                text=True,
                stdout=subprocess.DEVNULL,
                check=False,
            )
            rc2 = proc.returncode
        rc3 = _run_cmd(["sudo", "modprobe", mod], dry_run=dry_run)
        ok = (rc1 == 0) and (rc2 == 0) and (rc3 == 0)
        return ActionResult(check.label, ok, "loaded + persisted" if ok else "failed")

    if kind == "symlink":
        src = Path(str(p["source"]))
        tgt = Path(str(p["target"]))
        use_sudo = bool(p.get("use_sudo", True))
        if not src.exists():
            _log_err(f"Symlink source does not exist: {src}")
            return ActionResult(check.label, False, f"missing source {src}")
        prefix = ["sudo"] if use_sudo else []
        rc1 = _run_cmd([*prefix, "mkdir", "-p", str(tgt.parent)], dry_run=dry_run)
        rc2 = _run_cmd([*prefix, "ln", "-nfs", str(src), str(tgt)], dry_run=dry_run)
        ok = (rc1 == 0) and (rc2 == 0)
        return ActionResult(check.label, ok, f"linked -> {src}" if ok else "failed")

    if kind == "mise":
        if not p.get("config_exists"):
            _log_warn("~/.config/mise/config.toml not found — skipping mise install")
            return ActionResult(check.label, True, "skipped (no config.toml)")
        rc = _run_cmd(["mise", "install"], dry_run=dry_run)
        return ActionResult(check.label, rc == 0, "mise synced" if rc == 0 else f"rc={rc}")

    return ActionResult(check.label, False, f"unsupported check kind: {kind}")


def apply_all_drifted(
    report: AuditReport,
    *,
    include_packages: bool = True,
    include_services: bool = True,
    include_flatpak: bool = True,
    include_system: bool = True,
    group_filter: str | None = None,
    only_filter: set[str] | None = None,
    dry_run: bool = False,
    noconfirm: bool = False,
) -> list[ActionResult]:
    results: list[ActionResult] = []

    if include_packages:
        missing = report.missing_packages
        if group_filter:
            missing = [p for p in missing if p.group == group_filter]
        if only_filter:
            missing = [p for p in missing if p.name in only_filter]
        repo = [p.name for p in missing if p.origin == "repo"]
        aur = [p.name for p in missing if p.origin == "aur"]
        if repo or aur:
            results.extend(
                install_packages(
                    repo,
                    aur,
                    aur_helper=report.aur_helper,
                    dry_run=dry_run,
                    noconfirm=noconfirm,
                )
            )

    if include_flatpak and not group_filter:
        rem = [r.spec for r in report.flatpak_remotes if not r.present]
        apps = [a.spec for a in report.flatpak_apps if not a.installed]
        if only_filter:
            rem = [r for r in rem if r.name in only_filter]
            apps = [a for a in apps if a.app_id in only_filter]
        if rem or apps:
            results.extend(sync_flatpak(rem, apps, dry_run=dry_run))

    if include_system and not group_filter:
        checks = report.drifted_system_checks
        if only_filter:
            checks = [c for c in checks if c.check_id in only_filter or c.label in only_filter]
        if checks:
            print(f"\n{bold(C_GOLD)}◈ SYSTEM INVARIANTS ({len(checks)}){C_RESET}")
            print(rule())
            for chk in checks:
                results.append(apply_system_check(chk, dry_run=dry_run))

    if include_services and not group_filter:
        svcs = report.drifted_services
        if only_filter:
            svcs = [
                s
                for s in svcs
                if s.spec.unit in only_filter
                or (s.spec.package and s.spec.package in only_filter)
                or s.spec.unit.removesuffix(".service") in only_filter
            ]
        if svcs:
            print(f"\n{bold(C_GOLD)}◈ SYSTEMD SERVICES ({len(svcs)}){C_RESET}")
            print(rule())
            for s in svcs:
                results.append(sync_service(s.spec, action="enable", dry_run=dry_run))

    return results
