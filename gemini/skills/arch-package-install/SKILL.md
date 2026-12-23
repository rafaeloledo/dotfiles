---
name: arch-package-install
description: >-
  Mandatory workflow for installing, updating, or configuring software, CLI tools,
  daemons, or system services on this Arch Linux machine. Always activate this skill
  BEFORE downloading binaries from GitHub, running install scripts (curl | sh),
  creating manual ~/.local/bin installs, or pulling Docker images whenever the user
  asks to install any software or service.
---

# Arch Linux Package Installation Policy (`pacman` / `yay` First)

On this machine (Arch Linux), software must be managed through the system package manager (`pacman` / `yay` AUR) rather than ad-hoc binary downloads from GitHub or `curl | sh` scripts.

## Mandatory Procedure

### 1. Always Search Official Repos and AUR First
Before proposing or executing any installation, run read-only searches (no `sudo` required):

```bash
yay -Ss <software-name>
```

When relevant packages are found, inspect their `PKGBUILD` to see installed paths, config files, and systemd units:

```bash
yay -Gp <package-name>
```

### 2. Never Silently Fall Back to GitHub / Manual Binaries
* **DO NOT** download binaries from GitHub Releases into `~/.local/bin`, run `curl | sh` installers, or build from source as a workaround just because `sudo` requires a password in a non-interactive terminal.
* **DO NOT** assume a manual user-level install is acceptable without the user's explicit approval.

### 3. Handle Non-Interactive `sudo` Transparently
When the desired software exists in official repos or the AUR:

1. Check if non-interactive sudo is available (`sudo -n true 2>/dev/null`).
2. If `sudo` requires a password:
   * **Stop before installing manually.**
   * Report the exact package(s) found (`pacman`/`yay`), version, and relevant config/service files from the `PKGBUILD`.
   * Provide the exact `yay -S <package(s)>` command for the user to run in their terminal.
   * Offer to complete the configuration once installed, or ask if they explicitly prefer an alternative method (e.g., Docker, Nix, manual binary).

### 4. When Alternatives Are Allowed
Only install outside `pacman`/`yay` if:
* The user **explicitly requests** another method (e.g., Docker, GitHub binary, Nix, Flatpak, language-specific tool), **or**
* `yay -Ss` confirms the package does not exist in official repos or the AUR — and even then, state this clearly and confirm the fallback with the user before downloading.

### 5. Prevent Duplicate Installations
Before installing or migrating a tool, verify there are no conflicting copies across paths or systemd scopes:

```bash
which -a <binary>
pacman -Qs <name>
systemctl list-unit-files '*<name>*'
systemctl --user list-unit-files '*<name>*'
```

Never leave a manual `~/.local/bin` + `systemd --user` installation coexisting alongside a `/usr/bin` + system `systemd` package installed via `yay`.
