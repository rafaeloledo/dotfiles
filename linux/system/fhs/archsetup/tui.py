"""YoRHa // NieR:Automata interactive full-screen Terminal UI (zero external deps)."""

from __future__ import annotations

import os
import select
import shutil
import signal
import sys
import termios
import tty
from dataclasses import dataclass
from typing import Callable

from .audit import AuditReport, PackageStatus, ServiceStatus, SystemCheckStatus, UntrackedPackage, run_audit
from .executor import (
    ActionResult,
    apply_all_drifted,
    apply_system_check,
    install_packages,
    sync_flatpak,
    sync_service,
)
from .manifest import adopt_packages_into_toml, load_manifest, prune_packages_from_toml
from .theme import (
    BG_CANVAS,
    BG_GOLD,
    BG_PANEL,
    BG_SEL,
    C_AMBER,
    C_BG0_FG,
    C_BOLD,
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
    pad_ansi,
)

TABS = [
    ("1", "OVERVIEW"),
    ("2", "PACKAGES"),
    ("3", "SERVICES"),
    ("4", "SYSTEM"),
    ("5", "DRIFT"),
]


@dataclass
class _Row:
    kind: str  # header | item | spacer
    key: str = ""
    payload: object = None
    selectable: bool = False


class YorhaTUI:
    def __init__(self, report: AuditReport) -> None:
        self.report = report
        self.manifest = report.manifest
        self.tab = 0  # 0..4
        self.cursor = [0, 0, 0, 0, 0]
        self.scroll = [0, 0, 0, 0, 0]
        self.selected_pkgs: set[str] = set()
        self.selected_svcs: set[str] = set()
        self.selected_sys: set[str] = set()
        self.selected_drift: set[str] = set()

        self.filter_text = ""
        self.filtering = False
        self.pkg_only_missing = False
        self.drift_mode = "visible"  # visible | aur | repo | all
        self.status_msg = "READY // ALL SENSORS ONLINE"
        self.status_color = C_CYAN

        # Modal state: None | "adopt_group" | "confirm_prune"
        self.modal: str | None = None
        self.modal_cursor = 0

        self._orig_termios: list | None = None
        self._resized = False
        self._running = True

        self._preselect_missing()

    def _preselect_missing(self) -> None:
        self.selected_pkgs = {p.name for p in self.report.missing_packages}
        self.selected_svcs = {f"{s.spec.scope}:{s.spec.unit}" for s in self.report.drifted_services}
        self.selected_sys = {c.check_id for c in self.report.drifted_system_checks}
        for r in self.report.flatpak_remotes:
            if not r.present:
                self.selected_sys.add(f"fp_remote:{r.spec.name}")
        for a in self.report.flatpak_apps:
            if not a.installed:
                self.selected_sys.add(f"fp_app:{a.spec.app_id}")

    def _set_status(self, msg: str, color: str = C_CYAN) -> None:
        self.status_msg = msg
        self.status_color = color

    def _refresh_audit(self, status_note: str | None = None) -> None:
        self.manifest = load_manifest(self.manifest.path)
        self.report = run_audit(self.manifest)
        self._preselect_missing()
        self.selected_drift.clear()
        if status_note:
            self._set_status(status_note, C_GREEN)
        else:
            self._set_status(
                f"TELEMETRY UPDATED ({self.report.timestamp}) // SYNC {self.report.overall_sync_pct:.1f}%",
                C_CYAN,
            )

    # ------------------------------------------------------------------
    # Terminal lifecycle
    # ------------------------------------------------------------------

    def _enter_tui(self) -> None:
        fd = sys.stdin.fileno()
        self._orig_termios = termios.tcgetattr(fd)
        tty.setraw(fd)
        sys.stdout.write("\x1b[?1049h\x1b[?25l\x1b[2J\x1b[H")
        sys.stdout.flush()

    def _leave_tui(self) -> None:
        sys.stdout.write("\x1b[?25h\x1b[?1049l\x1b[0m")
        sys.stdout.flush()
        if self._orig_termios is not None:
            termios.tcsetattr(sys.stdin.fileno(), termios.TCSADRAIN, self._orig_termios)
            self._orig_termios = None

    def _run_external(self, title: str, fn: Callable[[], list[ActionResult]]) -> None:
        """Suspend TUI, run privileged/interactive commands cleanly, then resume."""
        self._leave_tui()
        try:
            cols = shutil.get_terminal_size((80, 24)).columns
            print(f"{C_GOLD}{'═' * min(cols, 84)}{C_RESET}")
            print(f"{bold(C_GOLD)}  ◈ YORHA // {title}{C_RESET}")
            print(f"{C_GOLD}{'═' * min(cols, 84)}{C_RESET}")
            results = fn()
            ok_n = sum(1 for r in results if r.ok)
            fail_n = sum(1 for r in results if not r.ok)
            print(f"\n{C_RULE}{'─' * min(cols, 84)}{C_RESET}")
            if not results:
                print(f"  {C_MUTED}No actions executed.{C_RESET}")
            elif fail_n == 0:
                print(f"  {C_GREEN}✓ COMPLETE{C_RESET} — {ok_n} operation(s) succeeded.")
            else:
                print(f"  {C_AMBER}! FINISHED WITH ISSUES{C_RESET} — {ok_n} ok, {fail_n} failed:")
                for r in results:
                    if not r.ok:
                        print(f"    {C_RED}✗{C_RESET} {r.label}: {r.message}")
            print(f"\n  {C_MUTED}Press [Enter] to return to YoRHa TUI...{C_RESET}", end="", flush=True)
            try:
                input()
            except EOFError:
                pass
        finally:
            self._enter_tui()
            self._refresh_audit(f"RECONCILIATION FINISHED // SYNC {self.report.overall_sync_pct:.1f}%")

    # ------------------------------------------------------------------
    # Key reading (raw stdin + ANSI escape decoding)
    # ------------------------------------------------------------------

    def _read_key(self) -> str:
        fd = sys.stdin.fileno()
        while True:
            if self._resized:
                self._resized = False
                return "RESIZE"
            r, _, _ = select.select([fd], [], [], 0.15)
            if not r:
                continue
            ch = os.read(fd, 1)
            if not ch:
                return "QUIT"
            b = ch[0]
            if b == 3:  # Ctrl-C
                return "CTRL_C"
            if b in (10, 13):
                return "ENTER"
            if b == 9:
                return "TAB"
            if b in (127, 8):
                return "BACKSPACE"
            if b == 27:  # Escape or CSI sequence
                seq = b""
                while select.select([fd], [], [], 0.025)[0]:
                    seq += os.read(fd, 1)
                    if len(seq) >= 6:
                        break
                if not seq:
                    return "ESC"
                if seq in (b"[A", b"OA"):
                    return "UP"
                if seq in (b"[B", b"OB"):
                    return "DOWN"
                if seq in (b"[C", b"OC"):
                    return "RIGHT"
                if seq in (b"[D", b"OD"):
                    return "LEFT"
                if seq == b"[Z":
                    return "SHIFT_TAB"
                if seq == b"[5~":
                    return "PGUP"
                if seq == b"[6~":
                    return "PGDN"
                if seq in (b"[H", b"OH"):
                    return "HOME"
                if seq in (b"[F", b"OF"):
                    return "END"
                return "UNKNOWN"
            try:
                return ch.decode("utf-8")
            except UnicodeDecodeError:
                return "UNKNOWN"

    # ------------------------------------------------------------------
    # Row builders per tab
    # ------------------------------------------------------------------

    def _package_rows(self) -> list[_Row]:
        rows: list[_Row] = []
        q = self.filter_text.lower().strip()
        by_group: dict[str, list[PackageStatus]] = {}
        for p in self.report.packages:
            if self.pkg_only_missing and p.installed:
                continue
            if q and q not in p.name.lower() and q not in p.group.lower() and q not in p.origin:
                continue
            by_group.setdefault(p.group, []).append(p)

        for grp in self.manifest.groups:
            pkgs = by_group.get(grp.name)
            if not pkgs:
                continue
            rows.append(_Row("header", key=f"grp:{grp.name}", payload=(grp, pkgs), selectable=False))
            for p in pkgs:
                rows.append(_Row("item", key=p.name, payload=p, selectable=True))
        return rows

    def _service_rows(self) -> list[_Row]:
        rows: list[_Row] = []
        q = self.filter_text.lower().strip()
        for scope, title in (("system", "SYSTEMD // SYSTEM UNITS"), ("user", "SYSTEMD // USER UNITS")):
            svcs = [
                s
                for s in self.report.services
                if s.spec.scope == scope
                and (not q or q in s.spec.unit.lower() or q in s.spec.description.lower())
            ]
            if not svcs:
                continue
            rows.append(_Row("header", key=f"scope:{scope}", payload=title, selectable=False))
            for s in svcs:
                rows.append(_Row("item", key=f"{s.spec.scope}:{s.spec.unit}", payload=s, selectable=True))
        return rows

    def _system_rows(self) -> list[_Row]:
        rows: list[_Row] = []
        q = self.filter_text.lower().strip()
        rows.append(_Row("header", key="hdr:sys", payload="SYSTEM INVARIANTS & OS CONFIG", selectable=False))
        for c in self.report.system_checks:
            if q and q not in c.label.lower() and q not in c.category.lower() and q not in c.actual.lower():
                continue
            rows.append(_Row("item", key=c.check_id, payload=("check", c), selectable=True))

        rows.append(_Row("header", key="hdr:fp", payload="FLATPAK REMOTES & APPLICATIONS", selectable=False))
        for r in self.report.flatpak_remotes:
            if q and q not in r.spec.name.lower():
                continue
            rows.append(_Row("item", key=f"fp_remote:{r.spec.name}", payload=("fp_remote", r), selectable=True))
        for a in self.report.flatpak_apps:
            if q and q not in a.spec.app_id.lower() and q not in a.spec.description.lower():
                continue
            rows.append(_Row("item", key=f"fp_app:{a.spec.app_id}", payload=("fp_app", a), selectable=True))
        return rows

    def _drift_rows(self) -> list[_Row]:
        rows: list[_Row] = []
        q = self.filter_text.lower().strip()

        # Section A: Declared but NOT installed (prunable)
        missing = [
            p for p in self.report.missing_packages
            if not q or q in p.name.lower() or q in p.group.lower()
        ]
        if missing:
            rows.append(
                _Row(
                    "header",
                    key="hdr:missing",
                    payload=f"DECLARED IN MANIFEST · NOT INSTALLED ({len(missing)}) — press [P] to prune",
                    selectable=False,
                )
            )
            for p in missing:
                rows.append(_Row("item", key=f"miss:{p.name}", payload=("missing", p), selectable=True))

        # Section B: Explicitly installed on system · NOT in manifest (adoptable)
        untracked: list[UntrackedPackage] = []
        for u in self.report.untracked:
            if self.drift_mode == "visible" and u.ignored:
                continue
            if self.drift_mode == "aur" and (u.ignored or u.origin != "aur"):
                continue
            if self.drift_mode == "repo" and (u.ignored or u.origin != "repo"):
                continue
            if q and q not in u.name.lower() and q not in u.origin:
                continue
            untracked.append(u)

        rows.append(
            _Row(
                "header",
                key="hdr:untracked",
                payload=(
                    f"UNTRACKED EXPLICIT PACKAGES [{self.drift_mode.upper()}] ({len(untracked)})"
                    " — [Space] select · [A] adopt into archlinux.toml"
                ),
                selectable=False,
            )
        )
        for u in untracked:
            rows.append(_Row("item", key=f"extra:{u.name}", payload=("extra", u), selectable=True))
        return rows

    def _active_rows(self) -> list[_Row]:
        if self.tab == 1:
            return self._package_rows()
        if self.tab == 2:
            return self._service_rows()
        if self.tab == 3:
            return self._system_rows()
        if self.tab == 4:
            return self._drift_rows()
        return []

    def _clamp_cursor(self, rows: list[_Row]) -> None:
        selectables = [i for i, r in enumerate(rows) if r.selectable]
        if not selectables:
            self.cursor[self.tab] = 0
            return
        cur = self.cursor[self.tab]
        if cur not in selectables:
            # Snap to nearest selectable
            nearest = min(selectables, key=lambda idx: abs(idx - cur))
            self.cursor[self.tab] = nearest

    def _move_cursor(self, rows: list[_Row], delta: int) -> None:
        selectables = [i for i, r in enumerate(rows) if r.selectable]
        if not selectables:
            return
        cur = self.cursor[self.tab]
        if cur not in selectables:
            self.cursor[self.tab] = selectables[0]
            return
        pos = selectables.index(cur)
        new_pos = max(0, min(len(selectables) - 1, pos + delta))
        self.cursor[self.tab] = selectables[new_pos]

    # ------------------------------------------------------------------
    # Frame rendering
    # ------------------------------------------------------------------

    def _render_header(self, width: int) -> list[str]:
        pct = self.report.overall_sync_pct
        bar = gauge_bar(round(pct), 100, width=18)
        left = (
            f"{BG_PANEL} {bold(C_GOLD)}◈ YORHA // ARCH-SETUP{C_RESET}{BG_PANEL}"
            f"  {C_MUTED}UNIT 042-SYS{C_RESET}{BG_PANEL}"
            f"  {C_RULE}│{C_RESET}{BG_PANEL} {C_FG}{self.report.user}@{self.report.hostname}{C_RESET}{BG_PANEL}"
            f"  {C_MUTED}{self.report.kernel}{C_RESET}{BG_PANEL}"
        )
        right = f"{BG_PANEL}{C_MUTED}SYNC {C_RESET}{BG_PANEL}{bar} {bold(C_GOLD)}{pct:5.1f}%{C_RESET}{BG_PANEL} "
        gap = max(1, width - len(_strip(left)) - len(_strip(right)))
        top_line = pad_ansi(f"{left}{BG_PANEL}{' ' * gap}{right}", width, fill_bg=BG_PANEL)

        # Tab strip
        parts = [f"{BG_CANVAS} "]
        for idx, (num, name) in enumerate(TABS):
            badge_extra = ""
            if idx == 1 and self.report.missing_packages:
                badge_extra = f"({len(self.report.missing_packages)})"
            elif idx == 2 and self.report.drifted_services:
                badge_extra = f"({len(self.report.drifted_services)})"
            elif idx == 3 and self.report.drifted_system_checks:
                badge_extra = f"({len(self.report.drifted_system_checks)})"
            elif idx == 4 and self.report.visible_untracked:
                badge_extra = f"({len(self.report.visible_untracked)})"

            label = f" [{num}] {name}{badge_extra} "
            if idx == self.tab:
                parts.append(f"{BG_GOLD}{C_BOLD}{C_BG0_FG}{label}{C_RESET}{BG_CANVAS} ")
            else:
                parts.append(f"{BG_PANEL}{C_MUTED}{label}{C_RESET}{BG_CANVAS} ")

        if self.filtering or self.filter_text:
            cursor_ch = "▌" if self.filtering else ""
            parts.append(
                f"  {C_CYAN}/{C_RESET}{BG_SEL} {C_FG}{self.filter_text}{C_GOLD}{cursor_ch} {C_RESET}"
            )

        tab_line = pad_ansi("".join(parts), width, fill_bg=BG_CANVAS)
        sep = pad_ansi(f"{C_GOLD}{'━' * width}{C_RESET}", width)
        return [top_line, tab_line, sep]

    def _render_overview(self, width: int, height: int) -> list[str]:
        lines: list[str] = []
        counts = self.report.summary_counts
        lines.append("")
        lines.append(f"  {bold(C_GOLD)}◈ SYSTEM TELEMETRY SNAPSHOT{C_RESET}   {C_MUTED}Manifest: {self.manifest.path}{C_RESET}")
        lines.append(f"  {C_RULE}{'─' * max(10, width - 4)}{C_RESET}")

        metrics = [
            ("Official Repo Packages", counts["repo"], "pacman -S"),
            ("AUR Packages", counts["aur"], f"{self.report.aur_helper} -S"),
            ("Systemd System Services", counts["sys_svc"], "systemctl"),
            ("Systemd User Services", counts["usr_svc"], "systemctl --user"),
            ("Flatpak Remotes & Apps", counts["flatpak"], "flatpak"),
            ("System Invariants", counts["system"], "os / symlinks / kmod"),
        ]
        bar_w = min(28, max(12, width - 58))
        for label, (done, total), hint in metrics:
            pct = 100.0 if total == 0 else (done / total) * 100.0
            st_col = C_GREEN if done == total else (C_AMBER if done > 0 else C_RED)
            icon = f"{C_GREEN}✓{C_RESET}" if done == total else f"{C_AMBER}!{C_RESET}"
            lines.append(
                f"  {icon} {C_FG}{label:<25}{C_RESET} {gauge_bar(done, total, bar_w)} "
                f"{st_col}{done:>3}/{total:<3}{C_RESET} {C_MUTED}({pct:5.1f}%)  {hint}{C_RESET}"
            )

        lines.append("")
        drift_n = self.report.total_drift_items
        hdr_col = C_GREEN if drift_n == 0 else C_AMBER
        lines.append(
            f"  {bold(C_GOLD)}◈ DRIFT & ACTION QUEUE{C_RESET}   "
            f"{hdr_col}{drift_n} required item(s) pending reconciliation{C_RESET}"
        )
        lines.append(f"  {C_RULE}{'─' * max(10, width - 4)}{C_RESET}")

        if drift_n == 0:
            lines.append(f"  {C_GREEN}✓{C_RESET} {C_FG}All declared packages, required services, flatpaks, and system invariants are synced.{C_RESET}")
        else:
            for p in self.report.missing_packages:
                tag = f"{C_CYAN}REPO{C_RESET}" if p.origin == "repo" else f"{C_GOLD}AUR {C_RESET}"
                lines.append(f"  {C_RED}✗{C_RESET} {C_MUTED}PACKAGE{C_RESET}  [{tag}] {C_FG}{p.name:<28}{C_RESET} {C_MUTED}group={p.group}{C_RESET}")
            for s in self.report.drifted_services:
                lines.append(
                    f"  {C_RED}✗{C_RESET} {C_MUTED}SERVICE{C_RESET}  [{C_GOLD}{s.spec.scope.upper():<4}{C_RESET}] "
                    f"{C_FG}{s.spec.unit:<28}{C_RESET} {C_AMBER}{s.enabled_state}/{s.active_state}{C_RESET}"
                )
            for r in self.report.flatpak_remotes:
                if not r.present:
                    lines.append(f"  {C_RED}✗{C_RESET} {C_MUTED}FLATPAK{C_RESET}  remote missing: {C_FG}{r.spec.name}{C_RESET}")
            for a in self.report.flatpak_apps:
                if not a.installed:
                    lines.append(f"  {C_RED}✗{C_RESET} {C_MUTED}FLATPAK{C_RESET}  app missing: {C_FG}{a.spec.app_id}{C_RESET}")
            for c in self.report.drifted_system_checks:
                lines.append(
                    f"  {C_AMBER}!{C_RESET} {C_MUTED}SYSTEM {C_RESET}  {C_FG}{c.label:<35}{C_RESET} "
                    f"{C_RED}{c.actual}{C_RESET} {C_MUTED}→{C_RESET} {C_GREEN}{c.expected}{C_RESET}"
                )

        # Optional services summary
        opt_svcs = [s for s in self.report.services if not s.is_required]
        if opt_svcs:
            lines.append("")
            lines.append(f"  {bold(C_GOLD)}◈ OPTIONAL SERVICES & UNTRACKED DRIFT{C_RESET}")
            lines.append(f"  {C_RULE}{'─' * max(10, width - 4)}{C_RESET}")
            opt_bits = []
            for s in opt_svcs:
                col = C_GREEN if s.active_state == "active" else C_MUTED
                opt_bits.append(f"{col}{s.spec.unit}({s.enabled_state}){C_RESET}")
            lines.append("  " + f"  {C_RULE}·{C_RESET}  ".join(opt_bits))
            untracked_repo = sum(1 for u in self.report.visible_untracked if u.origin == "repo")
            untracked_aur = sum(1 for u in self.report.visible_untracked if u.origin == "aur")
            lines.append(
                f"  {C_CYAN}▸{C_RESET} {C_MUTED}Untracked explicit packages on host:{C_RESET} "
                f"{C_FG}{untracked_repo} repo{C_RESET} · {C_GOLD}{untracked_aur} AUR{C_RESET}  "
                f"{C_MUTED}(open tab [5] DRIFT to adopt){C_RESET}"
            )

        lines.append("")
        lines.append(f"  {bold(C_GOLD)}◈ QUICK TACTICAL COMMANDS{C_RESET}")
        lines.append(f"  {C_RULE}{'─' * max(10, width - 4)}{C_RESET}")
        lines.append(
            f"  {C_GOLD}[a]{C_RESET} Apply ALL missing/drifted   "
            f"{C_GOLD}[p]{C_RESET} Install missing packages   "
            f"{C_GOLD}[s]{C_RESET} Sync drifted services   "
            f"{C_GOLD}[c]{C_RESET} Fix system invariants"
        )
        return lines[:height]

    def _render_list_tab(self, width: int, height: int) -> list[str]:
        rows = self._active_rows()
        self._clamp_cursor(rows)

        # Sub-toolbar
        toolbar = ""
        if self.tab == 1:
            mode_tag = f"{C_AMBER}MISSING ONLY{C_RESET}" if self.pkg_only_missing else f"{C_CYAN}ALL PACKAGES{C_RESET}"
            toolbar = (
                f"  {C_MUTED}VIEW:{C_RESET} {mode_tag}   "
                f"{C_MUTED}SELECTED:{C_RESET} {C_GOLD}{len(self.selected_pkgs)}{C_RESET}   "
                f"{C_MUTED}[Space] toggle · [m] missing · [f] filter missing · [Enter] install selected{C_RESET}"
            )
        elif self.tab == 2:
            toolbar = (
                f"  {C_MUTED}SELECTED:{C_RESET} {C_GOLD}{len(self.selected_svcs)}{C_RESET}   "
                f"{C_MUTED}[Space] select · [e] enable+start · [d] disable+stop · [R] restart · [Enter] sync selected{C_RESET}"
            )
        elif self.tab == 3:
            toolbar = (
                f"  {C_MUTED}SELECTED:{C_RESET} {C_GOLD}{len(self.selected_sys)}{C_RESET}   "
                f"{C_MUTED}[Space] toggle · [Enter] apply selected invariants & flatpaks{C_RESET}"
            )
        elif self.tab == 4:
            toolbar = (
                f"  {C_MUTED}MODE:{C_RESET} {C_GOLD}{self.drift_mode.upper()}{C_RESET}   "
                f"{C_MUTED}SELECTED:{C_RESET} {C_GOLD}{len(self.selected_drift)}{C_RESET}   "
                f"{C_MUTED}[v] cycle filter (visible/aur/repo/all) · [Space] select · [A] adopt · [P] prune{C_RESET}"
            )

        out = [toolbar, f"  {C_RULE}{'─' * max(10, width - 4)}{C_RESET}"]
        list_h = max(1, height - len(out))

        cur = self.cursor[self.tab]
        sc = self.scroll[self.tab]
        if cur < sc:
            sc = max(0, cur - 1)
        elif cur >= sc + list_h:
            sc = cur - list_h + 1
        sc = max(0, min(sc, max(0, len(rows) - list_h)))
        self.scroll[self.tab] = sc

        if not rows:
            out.append(f"  {C_MUTED}(no matching items){C_RESET}")
            return out

        visible = rows[sc : sc + list_h]
        for offset, row in enumerate(visible):
            abs_idx = sc + offset
            is_cur = abs_idx == cur and row.selectable
            out.append(self._format_row(row, is_cur, width))

        return out[:height]

    def _format_row(self, row: _Row, is_cur: bool, width: int) -> str:
        bg = BG_SEL if is_cur else ""
        ptr = f"{C_CYAN}▸{C_RESET}{bg}" if is_cur else " "

        if row.kind == "header":
            if self.tab == 1:
                grp, pkgs = row.payload
                synced = sum(1 for p in pkgs if p.installed)
                cnt_col = C_GREEN if synced == len(pkgs) else C_AMBER
                return (
                    f"  {bold(C_GOLD)}◈ {grp.name.upper():<13}{C_RESET} "
                    f"{cnt_col}{synced}/{len(pkgs)}{C_RESET}  {C_MUTED}{grp.description}{C_RESET}"
                )
            return f"  {bold(C_GOLD)}◈ {row.payload}{C_RESET}"

        if self.tab == 1:
            p: PackageStatus = row.payload
            chk = f"{C_GOLD}[x]{C_RESET}{bg}" if p.name in self.selected_pkgs else f"{C_MUTED}[ ]{C_RESET}{bg}"
            st = f"{C_GREEN}✓ SYNC{C_RESET}{bg}" if p.installed else f"{C_RED}✗ MISS{C_RESET}{bg}"
            orig = f"{C_CYAN}REPO{C_RESET}{bg}" if p.origin == "repo" else f"{C_GOLD}AUR {C_RESET}{bg}"
            ver = f"{C_MUTED}{p.version}{C_RESET}{bg}" if p.version else f"{C_RED}(not installed){C_RESET}{bg}"
            dep_note = "" if (not p.installed or p.explicit) else f" {C_MUTED}[dep]{C_RESET}{bg}"
            line = f"{bg}  {ptr} {chk} {st}  [{orig}]  {C_FG}{p.name:<28}{C_RESET}{bg} {ver}{dep_note}"
            return pad_ansi(line, width, fill_bg=bg)

        if self.tab == 2:
            s: ServiceStatus = row.payload
            chk = f"{C_GOLD}[x]{C_RESET}{bg}" if row.key in self.selected_svcs else f"{C_MUTED}[ ]{C_RESET}{bg}"
            if s.status == "ok":
                st = f"{C_GREEN}✓ OK  {C_RESET}{bg}"
            elif s.status == "optional_off":
                st = f"{C_MUTED}· OPT {C_RESET}{bg}"
            elif s.status == "missing_pkg":
                st = f"{C_RED}✗ NOPK{C_RESET}{bg}"
            else:
                st = f"{C_AMBER}! DRFT{C_RESET}{bg}"
            pol = f"{C_GOLD}REQ{C_RESET}{bg}" if s.is_required else f"{C_MUTED}OPT{C_RESET}{bg}"
            en_col = C_GREEN if s.enabled_state in ("enabled", "static") else C_AMBER
            ac_col = C_GREEN if s.active_state == "active" else (C_RED if s.active_state == "failed" else C_MUTED)
            line = (
                f"{bg}  {ptr} {chk} {st} [{pol}] {C_FG}{s.spec.unit:<28}{C_RESET}{bg} "
                f"{en_col}{s.enabled_state:<10}{C_RESET}{bg} {ac_col}{s.active_state:<9}{C_RESET}{bg} "
                f"{C_MUTED}{s.spec.description}{C_RESET}{bg}"
            )
            return pad_ansi(line, width, fill_bg=bg)

        if self.tab == 3:
            kind, item = row.payload
            chk = f"{C_GOLD}[x]{C_RESET}{bg}" if row.key in self.selected_sys else f"{C_MUTED}[ ]{C_RESET}{bg}"
            if kind == "check":
                c: SystemCheckStatus = item
                if c.status == "ok":
                    st = f"{C_GREEN}✓ OK  {C_RESET}{bg}"
                elif c.status == "optional":
                    st = f"{C_MUTED}· OPT {C_RESET}{bg}"
                else:
                    st = f"{C_AMBER}! DRFT{C_RESET}{bg}"
                act_col = C_GREEN if c.status == "ok" else (C_MUTED if c.status == "optional" else C_RED)
                line = (
                    f"{bg}  {ptr} {chk} {st} {C_FG}{c.label:<30}{C_RESET}{bg} "
                    f"{act_col}{c.actual:<28}{C_RESET}{bg} {C_MUTED}exp: {c.expected}{C_RESET}{bg}"
                )
                return pad_ansi(line, width, fill_bg=bg)
            if kind == "fp_remote":
                st = f"{C_GREEN}✓ OK  {C_RESET}{bg}" if item.present else f"{C_RED}✗ MISS{C_RESET}{bg}"
                line = f"{bg}  {ptr} {chk} {st} {C_FG}Remote: {item.spec.name:<22}{C_RESET}{bg} {C_MUTED}{item.spec.url}{C_RESET}{bg}"
                return pad_ansi(line, width, fill_bg=bg)
            st = f"{C_GREEN}✓ OK  {C_RESET}{bg}" if item.installed else f"{C_RED}✗ MISS{C_RESET}{bg}"
            line = f"{bg}  {ptr} {chk} {st} {C_FG}{item.spec.app_id:<30}{C_RESET}{bg} {C_MUTED}{item.spec.description}{C_RESET}{bg}"
            return pad_ansi(line, width, fill_bg=bg)

        if self.tab == 4:
            kind, item = row.payload
            chk = f"{C_GOLD}[x]{C_RESET}{bg}" if row.key in self.selected_drift else f"{C_MUTED}[ ]{C_RESET}{bg}"
            if kind == "missing":
                p: PackageStatus = item
                orig = f"{C_CYAN}REPO{C_RESET}{bg}" if p.origin == "repo" else f"{C_GOLD}AUR {C_RESET}{bg}"
                line = (
                    f"{bg}  {ptr} {chk} {C_RED}✗ MISS{C_RESET}{bg} [{orig}] "
                    f"{C_FG}{p.name:<28}{C_RESET}{bg} {C_MUTED}in archlinux.toml ({p.group}), not installed{C_RESET}{bg}"
                )
                return pad_ansi(line, width, fill_bg=bg)
            u: UntrackedPackage = item
            orig = f"{C_CYAN}REPO{C_RESET}{bg}" if u.origin == "repo" else f"{C_GOLD}AUR {C_RESET}{bg}"
            ign = f" {C_MUTED}[base/ignored]{C_RESET}{bg}" if u.ignored else ""
            line = (
                f"{bg}  {ptr} {chk} {C_AMBER}+ UNTR{C_RESET}{bg} [{orig}] "
                f"{C_FG}{u.name:<28}{C_RESET}{bg} {C_MUTED}{u.version}{C_RESET}{bg}{ign}"
            )
            return pad_ansi(line, width, fill_bg=bg)

        return ""

    def _render_modal_overlay(self, frame: list[str], width: int, height: int) -> None:
        if not self.modal:
            return
        box_w = min(56, max(36, width - 8))
        inner_w = box_w - 4
        box_lines: list[str] = []

        if self.modal == "adopt_group":
            box_lines.append(f"{BG_PANEL}{C_GOLD}┌{'─' * (box_w - 2)}┐{C_RESET}")
            box_lines.append(
                f"{BG_PANEL}{C_GOLD}│{C_RESET}{BG_PANEL} "
                + pad_ansi(f"{bold(C_GOLD)}◈ ADOPT INTO ARCHLINUX.TOML GROUP{C_RESET}", inner_w, fill_bg=BG_PANEL)
                + f"{BG_PANEL} {C_GOLD}│{C_RESET}"
            )
            box_lines.append(f"{BG_PANEL}{C_GOLD}├{'─' * (box_w - 2)}┤{C_RESET}")
            for idx, grp in enumerate(self.manifest.groups):
                bg = BG_SEL if idx == self.modal_cursor else BG_PANEL
                ptr = f"{C_CYAN}▸{C_RESET}{bg}" if idx == self.modal_cursor else " "
                text = f"{bg}{ptr} {C_FG}{grp.name:<14}{C_RESET}{bg} {C_MUTED}{grp.description}{C_RESET}{bg}"
                box_lines.append(
                    f"{BG_PANEL}{C_GOLD}│{C_RESET}{bg} "
                    + pad_ansi(text, inner_w, fill_bg=bg)
                    + f"{bg} {BG_PANEL}{C_GOLD}│{C_RESET}"
                )
            box_lines.append(f"{BG_PANEL}{C_GOLD}├{'─' * (box_w - 2)}┤{C_RESET}")
            hint = f"{C_MUTED}[↑/↓] choose · [Enter] confirm · [Esc] cancel{C_RESET}"
            box_lines.append(
                f"{BG_PANEL}{C_GOLD}│{C_RESET}{BG_PANEL} "
                + pad_ansi(hint, inner_w, fill_bg=BG_PANEL)
                + f"{BG_PANEL} {C_GOLD}│{C_RESET}"
            )
            box_lines.append(f"{BG_PANEL}{C_GOLD}└{'─' * (box_w - 2)}┘{C_RESET}")
        elif self.modal == "confirm_prune":
            missing_names = [p.name for p in self.report.missing_packages]
            box_lines.append(f"{BG_PANEL}{C_AMBER}┌{'─' * (box_w - 2)}┐{C_RESET}")
            box_lines.append(
                f"{BG_PANEL}{C_AMBER}│{C_RESET}{BG_PANEL} "
                + pad_ansi(f"{bold(C_AMBER)}! PRUNE UNINSTALLED PACKAGES FROM MANIFEST{C_RESET}", inner_w, fill_bg=BG_PANEL)
                + f"{BG_PANEL} {C_AMBER}│{C_RESET}"
            )
            box_lines.append(f"{BG_PANEL}{C_AMBER}├{'─' * (box_w - 2)}┤{C_RESET}")
            preview = ", ".join(missing_names[:6]) + ("..." if len(missing_names) > 6 else "")
            box_lines.append(
                f"{BG_PANEL}{C_AMBER}│{C_RESET}{BG_PANEL} "
                + pad_ansi(f"{C_FG}Remove {len(missing_names)} pkg(s): {preview}{C_RESET}", inner_w, fill_bg=BG_PANEL)
                + f"{BG_PANEL} {C_AMBER}│{C_RESET}"
            )
            box_lines.append(
                f"{BG_PANEL}{C_AMBER}│{C_RESET}{BG_PANEL} "
                + pad_ansi(f"{C_MUTED}[y/Enter] confirm prune · [n/Esc] cancel{C_RESET}", inner_w, fill_bg=BG_PANEL)
                + f"{BG_PANEL} {C_AMBER}│{C_RESET}"
            )
            box_lines.append(f"{BG_PANEL}{C_AMBER}└{'─' * (box_w - 2)}┘{C_RESET}")

        start_y = max(3, (height - len(box_lines)) // 2)
        pad_x = max(0, (width - box_w) // 2)
        for idx, line in enumerate(box_lines):
            y = start_y + idx
            if 0 <= y < len(frame):
                frame[y] = pad_ansi(f"{' ' * pad_x}{line}", width)

    def _render_footer(self, width: int) -> list[str]:
        sep = pad_ansi(f"{C_RULE}{'─' * width}{C_RESET}", width)
        status_line = pad_ansi(
            f"{BG_PANEL} {self.status_color}◈{C_RESET}{BG_PANEL} {self.status_color}{self.status_msg}{C_RESET}{BG_PANEL}",
            width,
            fill_bg=BG_PANEL,
        )
        keys = (
            f"{BG_CANVAS} {C_GOLD}[1-5/Tab]{C_RESET} Views  "
            f"{C_GOLD}[j/k/↑/↓]{C_RESET} Navigate  "
            f"{C_GOLD}[/]{C_RESET} Filter  "
            f"{C_GOLD}[r]{C_RESET} Re-audit  "
            f"{C_GOLD}[q]{C_RESET} Quit"
        )
        return [sep, status_line, pad_ansi(keys, width, fill_bg=BG_CANVAS)]

    def render(self) -> None:
        size = shutil.get_terminal_size((100, 30))
        width = max(40, size.columns)
        height = max(14, size.lines)

        header = self._render_header(width)
        footer = self._render_footer(width)
        body_h = max(4, height - len(header) - len(footer))

        if self.tab == 0:
            body = self._render_overview(width, body_h)
        else:
            body = self._render_list_tab(width, body_h)

        # Normalize body height
        padded_body = [pad_ansi(line, width) for line in body[:body_h]]
        while len(padded_body) < body_h:
            padded_body.append(" " * width)

        frame = header + padded_body + footer
        self._render_modal_overlay(frame, width, height)

        buf = ["\x1b[H"]
        for idx, line in enumerate(frame[:height]):
            buf.append(line)
            buf.append("\x1b[K")
            if idx < height - 1:
                buf.append("\r\n")
        buf.append("\x1b[J")
        sys.stdout.write("".join(buf))
        sys.stdout.flush()

    # ------------------------------------------------------------------
    # Input handlers
    # ------------------------------------------------------------------

    def _handle_modal_key(self, key: str) -> None:
        if self.modal == "adopt_group":
            n = len(self.manifest.groups)
            if key in ("ESC", "q"):
                self.modal = None
                self._set_status("ADOPT CANCELLED", C_MUTED)
            elif key in ("UP", "k"):
                self.modal_cursor = (self.modal_cursor - 1) % n
            elif key in ("DOWN", "j"):
                self.modal_cursor = (self.modal_cursor + 1) % n
            elif key == "ENTER":
                target_grp = self.manifest.groups[self.modal_cursor].name
                untracked_map = {u.name: u for u in self.report.untracked}
                repo_add: list[str] = []
                aur_add: list[str] = []
                for k in sorted(self.selected_drift):
                    if not k.startswith("extra:"):
                        continue
                    pkg = k.split(":", 1)[1]
                    u = untracked_map.get(pkg)
                    if not u:
                        continue
                    (aur_add if u.origin == "aur" else repo_add).append(pkg)
                added: list[str] = []
                if repo_add:
                    added.extend(adopt_packages_into_toml(self.manifest.path, target_grp, "repo", repo_add))
                if aur_add:
                    added.extend(adopt_packages_into_toml(self.manifest.path, target_grp, "aur", aur_add))
                self.modal = None
                self._refresh_audit(f"ADOPTED {len(added)} PACKAGE(S) INTO [packages.{target_grp}]")
        elif self.modal == "confirm_prune":
            if key in ("ESC", "n", "N", "q"):
                self.modal = None
                self._set_status("PRUNE CANCELLED", C_MUTED)
            elif key in ("y", "Y", "ENTER"):
                missing = {p.name for p in self.report.missing_packages}
                removed = prune_packages_from_toml(self.manifest.path, missing)
                self.modal = None
                self._refresh_audit(f"PRUNED {len(removed)} UNINSTALLED PACKAGE(S) FROM archlinux.toml")

    def _handle_filter_key(self, key: str) -> None:
        if key == "ESC":
            self.filter_text = ""
            self.filtering = False
            self._set_status("FILTER CLEARED", C_MUTED)
        elif key == "ENTER":
            self.filtering = False
            self._set_status(f"FILTER ACTIVE: '{self.filter_text}'" if self.filter_text else "READY", C_CYAN)
        elif key == "BACKSPACE":
            self.filter_text = self.filter_text[:-1]
        elif len(key) == 1 and key.isprintable():
            self.filter_text += key

    def _handle_key(self, key: str) -> None:
        if key in ("CTRL_C", "QUIT"):
            self._running = False
            return
        if key == "RESIZE":
            return
        if self.modal:
            self._handle_modal_key(key)
            return
        if self.filtering:
            self._handle_filter_key(key)
            return

        # Global navigation & commands
        if key == "q":
            self._running = False
            return
        if key == "ESC" and self.filter_text:
            self.filter_text = ""
            self._set_status("FILTER CLEARED", C_MUTED)
            return
        if key in ("1", "2", "3", "4", "5"):
            self.tab = int(key) - 1
            return
        if key in ("TAB", "RIGHT", "l"):
            self.tab = (self.tab + 1) % len(TABS)
            return
        if key in ("SHIFT_TAB", "LEFT", "h"):
            self.tab = (self.tab - 1) % len(TABS)
            return
        if key == "/":
            if self.tab == 0:
                self.tab = 1
            self.filtering = True
            return
        if key == "r":
            self._refresh_audit()
            return

        # Tab 0: Overview quick actions
        if self.tab == 0:
            if key == "a":
                self._run_external(
                    "RECONCILE ALL DRIFTED ITEMS",
                    lambda: apply_all_drifted(self.report),
                )
            elif key == "p":
                self._run_external(
                    "INSTALL MISSING PACKAGES",
                    lambda: apply_all_drifted(
                        self.report, include_services=False, include_flatpak=False, include_system=False
                    ),
                )
            elif key == "s":
                self._run_external(
                    "SYNC REQUIRED SYSTEMD SERVICES",
                    lambda: apply_all_drifted(
                        self.report, include_packages=False, include_flatpak=False, include_system=False
                    ),
                )
            elif key == "c":
                self._run_external(
                    "FIX SYSTEM INVARIANTS & FLATPAK",
                    lambda: apply_all_drifted(
                        self.report, include_packages=False, include_services=False
                    ),
                )
            return

        # List tabs (1..4)
        rows = self._active_rows()
        self._clamp_cursor(rows)

        if key in ("DOWN", "j"):
            self._move_cursor(rows, 1)
            return
        if key in ("UP", "k"):
            self._move_cursor(rows, -1)
            return
        if key == "PGDN":
            self._move_cursor(rows, 12)
            return
        if key == "PGUP":
            self._move_cursor(rows, -12)
            return
        if key in ("HOME", "g"):
            self._move_cursor(rows, -9999)
            return
        if key in ("END", "G"):
            self._move_cursor(rows, 9999)
            return

        cur_row = rows[self.cursor[self.tab]] if rows and self.cursor[self.tab] < len(rows) else None

        # Tab 1: Packages
        if self.tab == 1:
            if key == " " and cur_row and cur_row.selectable:
                if cur_row.key in self.selected_pkgs:
                    self.selected_pkgs.remove(cur_row.key)
                else:
                    self.selected_pkgs.add(cur_row.key)
            elif key == "f":
                self.pkg_only_missing = not self.pkg_only_missing
                self._set_status(
                    "SHOWING MISSING PACKAGES ONLY" if self.pkg_only_missing else "SHOWING ALL PACKAGES",
                    C_CYAN,
                )
            elif key == "m":
                self.selected_pkgs = {p.name for p in self.report.missing_packages}
                self._set_status(f"SELECTED {len(self.selected_pkgs)} MISSING PACKAGE(S)", C_GOLD)
            elif key == "c":
                self.selected_pkgs.clear()
                self._set_status("CLEARED PACKAGE SELECTION", C_MUTED)
            elif key in ("ENTER", "x"):
                if not self.selected_pkgs:
                    self._set_status("NO PACKAGES SELECTED — PRESS [Space] OR [m]", C_AMBER)
                    return
                by_name = {p.name: p for p in self.report.packages}
                repo = [n for n in sorted(self.selected_pkgs) if n in by_name and by_name[n].origin == "repo"]
                aur = [n for n in sorted(self.selected_pkgs) if n in by_name and by_name[n].origin == "aur"]
                self._run_external(
                    f"INSTALL {len(repo)} REPO + {len(aur)} AUR PACKAGES",
                    lambda: install_packages(repo, aur, aur_helper=self.report.aur_helper),
                )
            return

        # Tab 2: Services
        if self.tab == 2:
            if key == " " and cur_row and cur_row.selectable:
                if cur_row.key in self.selected_svcs:
                    self.selected_svcs.remove(cur_row.key)
                else:
                    self.selected_svcs.add(cur_row.key)
            elif key == "e" and cur_row and cur_row.selectable:
                svc: ServiceStatus = cur_row.payload
                self._run_external(
                    f"ENABLE & START {svc.spec.unit}",
                    lambda: [sync_service(svc.spec, action="enable")],
                )
            elif key == "d" and cur_row and cur_row.selectable:
                svc = cur_row.payload
                self._run_external(
                    f"DISABLE & STOP {svc.spec.unit}",
                    lambda: [sync_service(svc.spec, action="disable")],
                )
            elif key == "R" and cur_row and cur_row.selectable:
                svc = cur_row.payload
                self._run_external(
                    f"RESTART {svc.spec.unit}",
                    lambda: [sync_service(svc.spec, action="restart")],
                )
            elif key in ("ENTER", "x"):
                if not self.selected_svcs:
                    self._set_status("NO SERVICES SELECTED — PRESS [Space] OR [e]/[d]/[R]", C_AMBER)
                    return
                chosen = [
                    s for s in self.report.services
                    if f"{s.spec.scope}:{s.spec.unit}" in self.selected_svcs
                ]
                self._run_external(
                    f"ENABLE & START {len(chosen)} SERVICE(S)",
                    lambda: [sync_service(s.spec, action="enable") for s in chosen],
                )
            return

        # Tab 3: System invariants & Flatpak
        if self.tab == 3:
            if key == " " and cur_row and cur_row.selectable:
                if cur_row.key in self.selected_sys:
                    self.selected_sys.remove(cur_row.key)
                else:
                    self.selected_sys.add(cur_row.key)
            elif key in ("ENTER", "x"):
                if not self.selected_sys:
                    self._set_status("NO SYSTEM ITEMS SELECTED — PRESS [Space]", C_AMBER)
                    return

                def _apply_sel() -> list[ActionResult]:
                    res: list[ActionResult] = []
                    rems = [r.spec for r in self.report.flatpak_remotes if f"fp_remote:{r.spec.name}" in self.selected_sys]
                    apps = [a.spec for a in self.report.flatpak_apps if f"fp_app:{a.spec.app_id}" in self.selected_sys]
                    if rems or apps:
                        res.extend(sync_flatpak(rems, apps))
                    for c in self.report.system_checks:
                        if c.check_id in self.selected_sys:
                            res.append(apply_system_check(c))
                    return res

                self._run_external(f"APPLY {len(self.selected_sys)} SYSTEM ITEM(S)", _apply_sel)
            return

        # Tab 4: Drift (Adopt / Prune)
        if self.tab == 4:
            if key == " " and cur_row and cur_row.selectable:
                if cur_row.key in self.selected_drift:
                    self.selected_drift.remove(cur_row.key)
                else:
                    self.selected_drift.add(cur_row.key)
            elif key == "v":
                modes = ["visible", "aur", "repo", "all"]
                self.drift_mode = modes[(modes.index(self.drift_mode) + 1) % len(modes)]
                self._set_status(f"DRIFT VIEW: {self.drift_mode.upper()}", C_CYAN)
            elif key in ("A", "a"):
                extras = [k for k in self.selected_drift if k.startswith("extra:")]
                if not extras and cur_row and cur_row.selectable and cur_row.key.startswith("extra:"):
                    self.selected_drift.add(cur_row.key)
                    extras = [cur_row.key]
                if not extras:
                    self._set_status("SELECT UNTRACKED PACKAGE(S) WITH [Space] FIRST", C_AMBER)
                    return
                self.modal = "adopt_group"
                self.modal_cursor = 0
            elif key == "P":
                if not self.report.missing_packages:
                    self._set_status("NO UNINSTALLED PACKAGES TO PRUNE", C_GREEN)
                    return
                self.modal = "confirm_prune"

    def run(self) -> int:
        prev_winch = signal.getsignal(signal.SIGWINCH)

        def _on_winch(_signum: int, _frame: object) -> None:
            self._resized = True

        signal.signal(signal.SIGWINCH, _on_winch)
        self._enter_tui()
        try:
            while self._running:
                self.render()
                key = self._read_key()
                self._handle_key(key)
        finally:
            self._leave_tui()
            signal.signal(signal.SIGWINCH, prev_winch)
        return 0


def _strip(text: str) -> str:
    from .theme import ANSI_RE

    return ANSI_RE.sub("", text)
