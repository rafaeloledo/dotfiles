#!/usr/bin/env python3
"""On-demand WhatsApp sender for the whatsapp-notify skill using wacli."""

from __future__ import annotations

import argparse
import json
import shutil
import subprocess
import sys
from pathlib import Path

CONFIG_PATH = Path.home() / ".gemini/config/hooks/wacli-notify.json"


def load_cfg() -> dict:
    if CONFIG_PATH.is_file():
        return json.loads(CONFIG_PATH.read_text(encoding="utf-8"))
    return {}


def main() -> int:
    parser = argparse.ArgumentParser(description="Send on-demand WhatsApp message via wacli")
    parser.add_argument("--to", default=None, help="Override recipient JID/number")
    parser.add_argument("--project", default="", help="Optional project tag prefix")
    parser.add_argument("--message", "-m", default=None, help="Message text (or read stdin)")
    args = parser.parse_args()

    cfg = load_cfg()
    to = args.to or cfg.get("to")
    if not to:
        print(f"Missing recipient JID (--to or 'to' in {CONFIG_PATH}).", file=sys.stderr)
        return 1
    body = args.message if args.message is not None else sys.stdin.read()
    body = body.strip()
    if not body:
        print("Empty message; nothing sent.", file=sys.stderr)
        return 1

    text = f"[{args.project}]\n\n{body}" if args.project else body
    max_chars = int(cfg.get("max_chars") or 3000)
    if max_chars > 0 and len(text) > max_chars:
        text = text[: max_chars - 18].rstrip() + "\n\n[...truncado]"

    wacli_bin = shutil.which("wacli")
    if not wacli_bin:
        print("wacli not found in PATH.", file=sys.stderr)
        return 1

    cmd = [wacli_bin, "send", "text", "--to", str(to), "--json", "--message", text]
    if cfg.get("allow_self", True):
        cmd.append("--allow-self")
    lock_wait = str(cfg.get("lock_wait") or "15s").strip()
    if lock_wait:
        cmd.extend(["--lock-wait", lock_wait])

    res = subprocess.run(cmd, capture_output=True, text=True)
    if res.stdout:
        print(res.stdout.strip())
    if res.stderr:
        print(res.stderr.strip(), file=sys.stderr)
    return res.returncode


if __name__ == "__main__":
    raise SystemExit(main())
