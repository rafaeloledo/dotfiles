"""YoRHa // NieR:Automata TrueColor ANSI palette & rendering primitives.

Color values match yorhabar/style.css, katana, mako, and mem-purge:
  bg0   #0b0b0e  (11, 11, 14)    obsidian canvas
  bg1   #13131a  (19, 19, 26)    panel surface
  bg2   #1d1d26  (29, 29, 38)    rule / selection surface
  fg0   #dcdce8  (220, 220, 232) primary text
  fg1   #7a7a8e  (122, 122, 142) muted text
  gold  #c8a86a  (200, 168, 106) YoRHa gold accent
  cyan  #4fc8c8  (79, 200, 200)  tactical cyan
  green #7ec699  (126, 198, 153) synced / active
  amber #c89040  (200, 144, 64)  warning / optional
  red   #d65d5d  (214, 93, 93)   missing / drift / error
"""

from __future__ import annotations

import os
import re
import sys

ANSI_RE = re.compile(r"\x1b\[[0-9;?]*[A-Za-z]")


def _fg(r: int, g: int, b: int) -> str:
    return f"\x1b[38;2;{r};{g};{b}m"


def _bg(r: int, g: int, b: int) -> str:
    return f"\x1b[48;2;{r};{g};{b}m"


USE_COLOR = sys.stdout.isatty() and os.environ.get("NO_COLOR") is None

C_RESET = "\x1b[0m"
C_BOLD = "\x1b[1m"
C_DIM = "\x1b[2m"

# Foreground
C_BG0_FG = _fg(11, 11, 14)
C_FG = _fg(220, 220, 232)
C_MUTED = _fg(122, 122, 142)
C_RULE = _fg(58, 58, 76)
C_GOLD = _fg(200, 168, 106)
C_CYAN = _fg(79, 200, 200)
C_GREEN = _fg(126, 198, 153)
C_AMBER = _fg(200, 144, 64)
C_RED = _fg(214, 93, 93)

# Background
BG_CANVAS = _bg(11, 11, 14)
BG_PANEL = _bg(19, 19, 26)
BG_SEL = _bg(29, 29, 38)
BG_GOLD = _bg(200, 168, 106)
BG_CYAN = _bg(79, 200, 200)


def bold(color: str) -> str:
    return f"{C_BOLD}{color}"


def visible_len(text: str) -> int:
    return len(ANSI_RE.sub("", text))


def clip_ansi(text: str, max_width: int) -> str:
    """Truncate a string containing ANSI escapes to at most max_width visible cells."""
    if max_width <= 0:
        return ""
    if visible_len(text) <= max_width:
        return text

    out: list[str] = []
    vis = 0
    pos = 0
    limit = max(0, max_width - 1)
    while pos < len(text) and vis < limit:
        m = ANSI_RE.match(text, pos)
        if m:
            out.append(m.group(0))
            pos = m.end()
        else:
            out.append(text[pos])
            vis += 1
            pos += 1
    if max_width >= 1:
        out.append("…")
    out.append(C_RESET)
    return "".join(out)


def pad_ansi(text: str, width: int, *, fill_bg: str = "") -> str:
    """Clip and right-pad an ANSI string to exact visible width."""
    clipped = clip_ansi(text, width)
    rem = max(0, width - visible_len(clipped))
    if fill_bg:
        return f"{clipped}{fill_bg}{' ' * rem}{C_RESET}"
    return f"{clipped}{' ' * rem}"


def rule(width: int = 78, char: str = "─") -> str:
    return f"{C_RULE}{char * max(1, width)}{C_RESET}"


def gauge_bar(done: int, total: int, width: int = 24) -> str:
    """Render a YoRHa segmented progress gauge."""
    if total <= 0:
        filled = width
        pct = 100.0
    else:
        pct = max(0.0, min(100.0, (done / total) * 100.0))
        filled = round((done / total) * width)
    empty = max(0, width - filled)
    if pct >= 100.0:
        bar_col = C_GREEN
    elif pct >= 85.0:
        bar_col = C_CYAN
    elif pct >= 50.0:
        bar_col = C_AMBER
    else:
        bar_col = C_RED
    return (
        f"{C_MUTED}[{C_RESET}"
        f"{bar_col}{'█' * filled}{C_RESET}"
        f"{C_RULE}{'░' * empty}{C_RESET}"
        f"{C_MUTED}]{C_RESET}"
    )


def badge(label: str, color: str) -> str:
    return f"{color}[{label}]{C_RESET}"
