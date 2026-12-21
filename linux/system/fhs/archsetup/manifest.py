"""Declarative TOML manifest loader and surgical editor."""

from __future__ import annotations

import re
import tomllib
from dataclasses import dataclass, field
from pathlib import Path


@dataclass(frozen=True)
class PackageSpec:
    name: str
    group: str
    origin: str  # "repo" | "aur"


@dataclass(frozen=True)
class PackageGroup:
    name: str
    description: str
    repo: tuple[str, ...]
    aur: tuple[str, ...]

    @property
    def all_specs(self) -> list[PackageSpec]:
        items = [PackageSpec(p, self.name, "repo") for p in self.repo]
        items.extend(PackageSpec(p, self.name, "aur") for p in self.aur)
        return items


@dataclass(frozen=True)
class FlatpakRemote:
    name: str
    url: str


@dataclass(frozen=True)
class FlatpakApp:
    app_id: str
    remote: str
    description: str = ""


@dataclass(frozen=True)
class ServiceSpec:
    unit: str
    scope: str  # "system" | "user"
    policy: str  # "required" | "optional"
    package: str | None = None
    description: str = ""


@dataclass(frozen=True)
class SymlinkSpec:
    source: str
    target: str
    use_sudo: bool = True
    policy: str = "required"
    description: str = ""


@dataclass(frozen=True)
class SystemSpec:
    timezone: str | None = None
    local_rtc: bool | None = None
    shell: str | None = None
    default_browser: str | None = None
    groups: tuple[str, ...] = ()
    kernel_modules: tuple[str, ...] = ()
    run_mise_install: bool = False
    nix_unstable_channel: bool = False
    symlinks: tuple[SymlinkSpec, ...] = ()


@dataclass(frozen=True)
class Manifest:
    path: Path
    profile: str
    aur_helper: str
    dotfiles_dir: str
    groups: tuple[PackageGroup, ...]
    flatpak_remotes: tuple[FlatpakRemote, ...]
    flatpak_apps: tuple[FlatpakApp, ...]
    services: tuple[ServiceSpec, ...]
    system: SystemSpec
    ignore_extra_packages: frozenset[str] = field(default_factory=frozenset)

    @property
    def all_packages(self) -> list[PackageSpec]:
        out: list[PackageSpec] = []
        for g in self.groups:
            out.extend(g.all_specs)
        return out

    @property
    def package_names(self) -> set[str]:
        return {p.name for p in self.all_packages}

    def group_map(self) -> dict[str, PackageGroup]:
        return {g.name: g for g in self.groups}


def load_manifest(path: Path) -> Manifest:
    with path.open("rb") as fh:
        raw = tomllib.load(fh)

    meta = raw.get("meta", {})
    profile = str(meta.get("profile", "archlinux"))
    aur_helper = str(meta.get("aur_helper", "yay"))
    dotfiles_dir = str(meta.get("dotfiles_dir", "~/dotfiles"))

    seen: set[str] = set()
    groups: list[PackageGroup] = []
    for gname, gdata in raw.get("packages", {}).items():
        repo_list: list[str] = []
        aur_list: list[str] = []
        for pkg in gdata.get("repo", []):
            if pkg not in seen:
                seen.add(pkg)
                repo_list.append(pkg)
        for pkg in gdata.get("aur", []):
            if pkg not in seen:
                seen.add(pkg)
                aur_list.append(pkg)
        groups.append(
            PackageGroup(
                name=gname,
                description=str(gdata.get("description", "")),
                repo=tuple(repo_list),
                aur=tuple(aur_list),
            )
        )

    fp_raw = raw.get("flatpak", {})
    fp_remotes = tuple(
        FlatpakRemote(name=r["name"], url=r["url"])
        for r in fp_raw.get("remotes", [])
    )
    fp_apps = tuple(
        FlatpakApp(
            app_id=a["id"],
            remote=a.get("remote", "flathub"),
            description=a.get("description", ""),
        )
        for a in fp_raw.get("apps", [])
    )

    services: list[ServiceSpec] = []
    svc_raw = raw.get("services", {})
    for scope in ("system", "user"):
        for item in svc_raw.get(scope, []):
            services.append(
                ServiceSpec(
                    unit=item["unit"],
                    scope=scope,
                    policy=item.get("policy", "required"),
                    package=item.get("package"),
                    description=item.get("description", ""),
                )
            )

    sys_raw = raw.get("system", {})
    symlinks = tuple(
        SymlinkSpec(
            source=s["source"],
            target=s["target"],
            use_sudo=bool(s.get("sudo", True)),
            policy=s.get("policy", "required"),
            description=s.get("description", ""),
        )
        for s in sys_raw.get("symlinks", [])
    )
    system = SystemSpec(
        timezone=sys_raw.get("timezone"),
        local_rtc=sys_raw.get("local_rtc"),
        shell=sys_raw.get("shell"),
        default_browser=sys_raw.get("default_browser"),
        groups=tuple(sys_raw.get("groups", ())),
        kernel_modules=tuple(sys_raw.get("kernel_modules", ())),
        run_mise_install=bool(sys_raw.get("run_mise_install", False)),
        nix_unstable_channel=bool(sys_raw.get("nix_unstable_channel", False)),
        symlinks=symlinks,
    )

    audit_raw = raw.get("audit", {})
    ignore_extra = frozenset(audit_raw.get("ignore_extra_packages", ()))

    return Manifest(
        path=path,
        profile=profile,
        aur_helper=aur_helper,
        dotfiles_dir=dotfiles_dir,
        groups=tuple(groups),
        flatpak_remotes=fp_remotes,
        flatpak_apps=fp_apps,
        services=tuple(services),
        system=system,
        ignore_extra_packages=ignore_extra,
    )


def prune_packages_from_toml(path: Path, to_remove: set[str]) -> list[str]:
    """Surgically remove packages from [packages.*] arrays while preserving formatting."""
    if not to_remove:
        return []

    lines = path.read_text(encoding="utf-8").splitlines(keepends=True)
    in_pkg_section = False
    in_array = False
    removed: list[str] = []
    out: list[str] = []

    section_re = re.compile(r"^\s*\[([^\]]+)\]\s*$")
    array_start_re = re.compile(r"^\s*(repo|aur)\s*=\s*\[(.*)$")
    entry_re = re.compile(r'^\s*"([^"]+)"\s*,?\s*(?:#.*)?$')

    for line in lines:
        sec = section_re.match(line)
        if sec:
            in_pkg_section = sec.group(1).startswith("packages.")
            in_array = False
            out.append(line)
            continue

        if in_pkg_section:
            start = array_start_re.match(line)
            if start:
                rest = start.group(2)
                if "]" in rest:
                    # Single-line array
                    items = re.findall(r'"([^"]+)"', rest)
                    kept = [p for p in items if p not in to_remove]
                    for p in items:
                        if p in to_remove:
                            removed.append(p)
                    if kept:
                        inner = ", ".join(f'"{p}"' for p in kept)
                        out.append(f"{start.group(1)} = [{inner}]\n")
                    else:
                        out.append(f"{start.group(1)} = []\n")
                    continue
                in_array = True
                out.append(line)
                continue

            if in_array:
                if line.strip().startswith("]"):
                    in_array = False
                    out.append(line)
                    continue
                m = entry_re.match(line)
                if m and m.group(1) in to_remove:
                    removed.append(m.group(1))
                    continue

        out.append(line)

    if removed:
        path.write_text("".join(out), encoding="utf-8")
    return removed


def adopt_packages_into_toml(
    path: Path, group: str, origin: str, pkgs: list[str]
) -> list[str]:
    """Surgically add packages into [packages.<group>] repo/aur array (sorted)."""
    if origin not in ("repo", "aur") or not pkgs:
        return []

    manifest = load_manifest(path)
    existing_all = manifest.package_names
    to_add = sorted({p for p in pkgs if p not in existing_all})
    if not to_add:
        return []

    text = path.read_text(encoding="utf-8")
    lines = text.splitlines(keepends=True)

    target_header = f"[packages.{group}]"
    section_re = re.compile(r"^\s*\[([^\]]+)\]\s*$")
    key_re = re.compile(rf"^\s*{origin}\s*=\s*\[(.*)$")

    sec_start = -1
    sec_end = len(lines)
    for idx, line in enumerate(lines):
        if line.strip() == target_header:
            sec_start = idx
            continue
        if sec_start != -1 and idx > sec_start and section_re.match(line):
            sec_end = idx
            break

    if sec_start == -1:
        raise ValueError(f"Package group '{group}' not found in {path}")

    key_start = -1
    key_end = -1
    current_items: list[str] = []

    for idx in range(sec_start + 1, sec_end):
        m = key_re.match(lines[idx])
        if m:
            key_start = idx
            rest = m.group(1)
            if "]" in rest:
                key_end = idx
                current_items = re.findall(r'"([^"]+)"', rest)
            else:
                for j in range(idx + 1, sec_end):
                    if lines[j].strip().startswith("]"):
                        key_end = j
                        break
                    current_items.extend(re.findall(r'"([^"]+)"', lines[j]))
            break

    merged = sorted(set(current_items) | set(to_add))
    new_block = [f"{origin} = [\n"]
    for item in merged:
        new_block.append(f'  "{item}",\n')
    new_block.append("]\n")

    if key_start != -1 and key_end != -1:
        lines[key_start : key_end + 1] = new_block
    else:
        lines[sec_end:sec_end] = new_block

    path.write_text("".join(lines), encoding="utf-8")
    return to_add
