"""CLI entrypoint & YoRHa ANSI audit/diff report formatters."""

from __future__ import annotations

import argparse
import json
import os
import sys
import termios
import tty
from pathlib import Path

from . import __version__
from .audit import AuditReport, run_audit
from .executor import apply_all_drifted
from .manifest import adopt_packages_into_toml, load_manifest, prune_packages_from_toml
from .theme import (
    C_AMBER,
    C_CYAN,
    C_FG,
    C_GOLD,
    C_GREEN,
    C_MUTED,
    C_RED,
    C_RESET,
    C_RULE,
    bold,
    gauge_bar,
    rule,
)
from .tui import YorhaTUI


def print_audit_report(report: AuditReport, *, verbose: bool = False) -> None:
    counts = report.summary_counts
    print(f"{C_GOLD}{'═' * 78}{C_RESET}")
    print(
        f"  {bold(C_GOLD)}◈ YORHA // ARCHLINUX SETUP & SERVICE AUDIT{C_RESET}   "
        f"{C_MUTED}v{__version__} · {report.user}@{report.hostname} ({report.kernel}){C_RESET}"
    )
    print(
        f"  {C_MUTED}Manifest:{C_RESET} {C_FG}{report.manifest.path}{C_RESET}   "
        f"{C_MUTED}Sync:{C_RESET} {gauge_bar(round(report.overall_sync_pct), 100, 18)} "
        f"{bold(C_GOLD)}{report.overall_sync_pct:.1f}%{C_RESET}"
    )
    print(f"{C_GOLD}{'═' * 78}{C_RESET}")

    # Telemetry bars
    print(f"\n{bold(C_GOLD)}◈ TELEMETRY SUMMARY{C_RESET}")
    print(rule(78))
    rows = [
        ("Official Repo Packages", counts["repo"]),
        ("AUR Packages", counts["aur"]),
        ("Systemd System Services", counts["sys_svc"]),
        ("Systemd User Services", counts["usr_svc"]),
        ("Flatpak Remotes & Apps", counts["flatpak"]),
        ("System Invariants", counts["system"]),
    ]
    for label, (done, total) in rows:
        pct = 100.0 if total == 0 else (done / total) * 100.0
        col = C_GREEN if done == total else (C_AMBER if done > 0 else C_RED)
        icon = f"{C_GREEN}✓{C_RESET}" if done == total else f"{C_AMBER}!{C_RESET}"
        print(f"  {icon} {C_FG}{label:<26}{C_RESET} {gauge_bar(done, total, 24)} {col}{done:>3}/{total:<3}{C_RESET} ({pct:5.1f}%)")

    # Missing packages
    print(f"\n{bold(C_GOLD)}◈ PACKAGES{C_RESET}")
    print(rule(78))
    if not report.missing_packages:
        print(f"  {C_GREEN}✓{C_RESET} All {len(report.packages)} declared packages are installed.")
    else:
        for p in report.missing_packages:
            tag = f"{C_CYAN}REPO{C_RESET}" if p.origin == "repo" else f"{C_GOLD}AUR {C_RESET}"
            print(f"  {C_RED}✗ MISS{C_RESET} [{tag}] {C_FG}{p.name:<28}{C_RESET} {C_MUTED}group={p.group}{C_RESET}")
    if verbose:
        for grp in report.manifest.groups:
            pkgs = [p for p in report.packages if p.group == grp.name]
            ok = sum(1 for p in pkgs if p.installed)
            print(f"  {C_MUTED}  · {grp.name:<12} {ok:>2}/{len(pkgs):<2}  {grp.description}{C_RESET}")

    # Services
    print(f"\n{bold(C_GOLD)}◈ SYSTEMD SERVICES{C_RESET}")
    print(rule(78))
    for s in report.services:
        if s.status == "ok":
            st = f"{C_GREEN}✓ OK  {C_RESET}"
        elif s.status == "optional_off":
            st = f"{C_MUTED}· OPT {C_RESET}"
        elif s.status == "missing_pkg":
            st = f"{C_RED}✗ NOPK{C_RESET}"
        else:
            st = f"{C_AMBER}! DRFT{C_RESET}"
        scope = f"{C_GOLD}SYS{C_RESET}" if s.spec.scope == "system" else f"{C_CYAN}USR{C_RESET}"
        pol = "REQ" if s.is_required else "OPT"
        print(
            f"  {st} [{scope}/{pol}] {C_FG}{s.spec.unit:<28}{C_RESET} "
            f"{C_MUTED}enabled={s.enabled_state:<9} active={s.active_state:<9}{C_RESET}"
        )

    # System invariants & Flatpak
    print(f"\n{bold(C_GOLD)}◈ SYSTEM INVARIANTS & FLATPAK{C_RESET}")
    print(rule(78))
    for c in report.system_checks:
        if c.status == "ok":
            st = f"{C_GREEN}✓ OK  {C_RESET}"
        elif c.status == "optional":
            st = f"{C_MUTED}· OPT {C_RESET}"
        else:
            st = f"{C_AMBER}! DRFT{C_RESET}"
        print(f"  {st} {C_FG}{c.label:<30}{C_RESET} {C_MUTED}actual={c.actual}{C_RESET}")
    for r in report.flatpak_remotes:
        st = f"{C_GREEN}✓ OK  {C_RESET}" if r.present else f"{C_RED}✗ MISS{C_RESET}"
        print(f"  {st} {C_FG}Flatpak remote: {r.spec.name:<14}{C_RESET} {C_MUTED}{r.spec.url}{C_RESET}")
    for a in report.flatpak_apps:
        st = f"{C_GREEN}✓ OK  {C_RESET}" if a.installed else f"{C_RED}✗ MISS{C_RESET}"
        print(f"  {st} {C_FG}Flatpak app: {a.spec.app_id}{C_RESET}")

    # Untracked drift hint
    vis_repo = [u for u in report.visible_untracked if u.origin == "repo"]
    vis_aur = [u for u in report.visible_untracked if u.origin == "aur"]
    print(f"\n{bold(C_GOLD)}◈ UNTRACKED EXPLICIT PACKAGES{C_RESET}")
    print(rule(78))
    print(
        f"  {C_CYAN}▸{C_RESET} {len(vis_repo)} official repo · {len(vis_aur)} AUR package(s) installed explicitly "
        f"outside archlinux.toml {C_MUTED}(run `setup-archlinux diff` or TUI tab [5] DRIFT){C_RESET}"
    )
    if vis_aur:
        print(f"  {C_MUTED}  AUR:{C_RESET} {', '.join(u.name for u in vis_aur[:14])}" + (" ..." if len(vis_aur) > 14 else ""))
    print()


def print_diff(report: AuditReport) -> None:
    print(f"{bold(C_GOLD)}◈ YORHA // ARCH-SETUP DRIFT REPORT{C_RESET}")
    print(rule(78))

    print(f"\n{C_RED}[-] DECLARED IN MANIFEST · NOT INSTALLED ({len(report.missing_packages)}){C_RESET}")
    if report.missing_packages:
        for p in report.missing_packages:
            print(f"  - {p.name} ({p.origin}, group={p.group})")
    else:
        print(f"  {C_MUTED}(none){C_RESET}")

    vis_aur = [u for u in report.visible_untracked if u.origin == "aur"]
    vis_repo = [u for u in report.visible_untracked if u.origin == "repo"]
    print(f"\n{C_GOLD}[+] EXPLICIT AUR PACKAGES NOT IN MANIFEST ({len(vis_aur)}){C_RESET}")
    if vis_aur:
        print("  " + ", ".join(u.name for u in vis_aur))
    else:
        print(f"  {C_MUTED}(none){C_RESET}")

    print(f"\n{C_CYAN}[+] EXPLICIT REPO PACKAGES NOT IN MANIFEST ({len(vis_repo)}){C_RESET}")
    if vis_repo:
        print("  " + ", ".join(u.name for u in vis_repo))
    else:
        print(f"  {C_MUTED}(none){C_RESET}")

    print(f"\n{C_AMBER}[!] DRIFTED REQUIRED SERVICES ({len(report.drifted_services)}){C_RESET}")
    if report.drifted_services:
        for s in report.drifted_services:
            print(f"  ! [{s.spec.scope}] {s.spec.unit} (enabled={s.enabled_state}, active={s.active_state})")
    else:
        print(f"  {C_MUTED}(none){C_RESET}")

    print(f"\n{C_AMBER}[!] DRIFTED SYSTEM INVARIANTS ({len(report.drifted_system_checks)}){C_RESET}")
    if report.drifted_system_checks:
        for c in report.drifted_system_checks:
            print(f"  ! {c.label}: actual='{c.actual}' expected='{c.expected}'")
    else:
        print(f"  {C_MUTED}(none){C_RESET}")
    print()


def build_parser(default_manifest: Path) -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="setup-archlinux",
        description="YoRHa // Arch Linux Declarative Setup, Package & Service Auditor (TUI + CLI)",
    )
    parser.add_argument(
        "-m",
        "--manifest",
        type=Path,
        default=default_manifest,
        help=f"Path to declarative TOML manifest (default: {default_manifest})",
    )
    parser.add_argument("--version", action="version", version=f"setup-archlinux {__version__}")

    sub = parser.add_subparsers(dest="command")

    sub.add_parser("tui", help="Launch interactive YoRHa terminal UI (default on TTY)")

    p_audit = sub.add_parser("audit", help="Run read-only package, service & system audit")
    p_audit.add_argument("--json", action="store_true", help="Output machine-readable JSON")
    p_audit.add_argument("-v", "--verbose", action="store_true", help="Show per-group breakdown")

    sub.add_parser("diff", help="Show drift between archlinux.toml and live system")

    p_apply = sub.add_parser("apply", help="Reconcile missing/drifted packages, services & invariants")
    p_apply.add_argument("--dry-run", action="store_true", help="Print commands without executing")
    p_apply.add_argument("-y", "--yes", action="store_true", help="Pass --noconfirm to pacman/yay")
    p_apply.add_argument("-g", "--group", help="Install missing packages from one group only")
    p_apply.add_argument(
        "--only",
        help="Comma-separated item filter (e.g. --only tailscale or --only tailscale,kmod:i2c-dev)",
    )
    p_apply.add_argument("--packages", action="store_true", help="Only reconcile packages")
    p_apply.add_argument("--services", action="store_true", help="Only reconcile services")
    p_apply.add_argument("--flatpak", action="store_true", help="Only reconcile flatpak")
    p_apply.add_argument("--system", action="store_true", help="Only reconcile system invariants")

    p_prune = sub.add_parser("prune", help="Remove packages from archlinux.toml that are not installed")
    p_prune.add_argument("--dry-run", action="store_true", help="Show what would be pruned without writing")

    p_adopt = sub.add_parser("adopt", help="Add installed explicit package(s) into archlinux.toml")
    p_adopt.add_argument("-g", "--group", required=True, help="Target group in archlinux.toml")
    p_adopt.add_argument("packages", nargs="+", help="Package name(s) to adopt")

    return parser


def _wait_if_katana_tty() -> None:
    """When launched as a one-shot CLI command inside Katana's Ghostty window, hold until Enter/q."""
    if os.environ.get("KATANA_TTY") != "1":
        return
    if not (sys.stdin.isatty() and sys.stdout.isatty()):
        return
    print(f"  {C_MUTED}Press [Enter] or [q] to close...{C_RESET}", end="", flush=True)
    fd = sys.stdin.fileno()
    old = termios.tcgetattr(fd)
    try:
        tty.setraw(fd)
        while True:
            ch = os.read(fd, 1)
            if not ch or ch in (b"\r", b"\n", b"q", b"Q", b"\x03"):
                break
    finally:
        termios.tcsetattr(fd, termios.TCSADRAIN, old)
        print()


def main(argv: list[str] | None = None, *, default_manifest: Path | None = None) -> int:
    if default_manifest is None:
        default_manifest = Path(__file__).resolve().parent.parent / "archlinux.toml"

    parser = build_parser(default_manifest)
    args = parser.parse_args(argv)

    manifest_path: Path = args.manifest.expanduser().resolve()
    if not manifest_path.exists():
        print(f"{C_RED}✗ Manifest not found:{C_RESET} {manifest_path}", file=sys.stderr)
        return 2

    manifest = load_manifest(manifest_path)
    report = run_audit(manifest)

    cmd = args.command
    if cmd is None:
        if sys.stdin.isatty() and sys.stdout.isatty():
            cmd = "tui"
        else:
            cmd = "audit"

    if cmd == "tui":
        if not (sys.stdin.isatty() and sys.stdout.isatty()):
            print(f"{C_AMBER}! No interactive TTY detected — falling back to audit report.{C_RESET}", file=sys.stderr)
            print_audit_report(report)
            return 0
        return YorhaTUI(report).run()

    if cmd == "audit":
        if getattr(args, "json", False):
            print(json.dumps(report.to_dict(), indent=2))
            return 0
        print_audit_report(report, verbose=getattr(args, "verbose", False))
        _wait_if_katana_tty()
        return 0 if report.total_drift_items == 0 else 1

    if cmd == "diff":
        print_diff(report)
        _wait_if_katana_tty()
        return 0

    if cmd == "apply":
        any_scope = args.packages or args.services or args.flatpak or args.system
        inc_pkg = args.packages if any_scope else True
        inc_svc = args.services if any_scope else True
        inc_fp = args.flatpak if any_scope else True
        inc_sys = args.system if any_scope else True
        only_set = {x.strip() for x in args.only.split(",") if x.strip()} if args.only else None

        results = apply_all_drifted(
            report,
            include_packages=inc_pkg,
            include_services=inc_svc,
            include_flatpak=inc_fp,
            include_system=inc_sys,
            group_filter=args.group,
            only_filter=only_set,
            dry_run=args.dry_run,
            noconfirm=args.yes,
        )
        if not results:
            print(f"  {C_GREEN}✓{C_RESET} Nothing to reconcile — system matches manifest for selected scope.")
            return 0
        failed = [r for r in results if not r.ok]
        print(f"\n{rule(78)}")
        if failed:
            print(f"  {C_RED}✗{C_RESET} {len(results) - len(failed)} succeeded, {len(failed)} failed.")
            return 1
        print(f"  {C_GREEN}✓{C_RESET} All {len(results)} operation(s) completed successfully.")
        return 0

    if cmd == "prune":
        missing = [p.name for p in report.missing_packages]
        if not missing:
            print(f"  {C_GREEN}✓{C_RESET} All declared packages in {manifest_path.name} are installed. Nothing to prune.")
            return 0
        if args.dry_run:
            print(f"  {C_AMBER}[DRY-RUN]{C_RESET} Would prune {len(missing)} uninstalled package(s): {', '.join(missing)}")
            return 0
        removed = prune_packages_from_toml(manifest_path, set(missing))
        print(f"  {C_GREEN}✓{C_RESET} Pruned {len(removed)} package(s) from {manifest_path}: {', '.join(removed)}")
        return 0

    if cmd == "adopt":
        valid_groups = manifest.group_map()
        if args.group not in valid_groups:
            print(
                f"{C_RED}✗ Unknown group '{args.group}'. Available: {', '.join(valid_groups)}{C_RESET}",
                file=sys.stderr,
            )
            return 2
        untracked_map = {u.name: u for u in report.untracked}
        repo_add: list[str] = []
        aur_add: list[str] = []
        for pkg in args.packages:
            if pkg in manifest.package_names:
                print(f"  {C_MUTED}· {pkg} is already declared in {manifest_path.name}{C_RESET}")
                continue
            u = untracked_map.get(pkg)
            if u and u.origin == "aur":
                aur_add.append(pkg)
            else:
                repo_add.append(pkg)
        added: list[str] = []
        if repo_add:
            added.extend(adopt_packages_into_toml(manifest_path, args.group, "repo", repo_add))
        if aur_add:
            added.extend(adopt_packages_into_toml(manifest_path, args.group, "aur", aur_add))
        print(f"  {C_GREEN}✓{C_RESET} Adopted {len(added)} package(s) into [packages.{args.group}]: {', '.join(added)}")
        return 0

    return 0
