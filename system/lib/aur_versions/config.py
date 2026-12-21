from pathlib import Path

CACHE_PATH = Path.home() / ".cache" / "yorhabar" / "aur-versions.json"
CACHE_DEBOUNCE_S = 15  # skip a second fetch when --notify signals yorhabar
BAR_SIGNAL = "11"  # must match custom:aur signal in yorhabar/config.toml
ICON = ""

# Local AUR clones. `source` selects a handler in sources.SOURCES.
REPOS = [
    {
        "name": "grok-bot-bin",
        "dir": Path.home() / "repos" / "aur" / "grok-bot-bin",
        "source": "grok-bot",
    },
    {
        "name": "auto-subs-bin",
        "dir": Path.home() / "repos" / "aur" / "auto-subs-bin",
        "source": "auto-subs",
    },
]
