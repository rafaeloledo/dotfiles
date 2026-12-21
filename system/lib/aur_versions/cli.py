import sys

from .cache import load_payload
from .checks import run_checks
from .notify import notify
from .bar import bar_line, payload_from, signal_bar


# --notify implies refresh + notify-send + yorhabar signal. Always prints JSON, exits 0.
def main() -> int:
    notify_user = "--notify" in sys.argv
    payload = load_payload(
        force=notify_user or "--refresh" in sys.argv,
        build=lambda: payload_from(run_checks()),
    )
    if notify_user:
        notify(payload)
        signal_bar()
    print(bar_line(payload), flush=True)
    return 0
