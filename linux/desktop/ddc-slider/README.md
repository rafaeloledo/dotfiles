# ddc-slider

DDC/CI brightness applet for external monitors (`ddcutil`), designed for **yorhabar**.

Hover shows a three-row tooltip; click opens a native GTK overlay with the same panel. On a TTY, `ddc-slider` prints that panel as text.

## Requirements

| Package | Purpose |
|---------|---------|
| `ddcutil` | DDC/CI over I2C |
| `gtk4-layer-shell` | Native overlay on Wayland |
| Monitor with DDC/CI enabled | Hardware / cable dependent |
| `i2c` group (typical on Arch) | Access to `/dev/i2c-*` |

```bash
ddcutil detect
ddcutil getvcp 10 --display 1
```

## Install

```bash
just ddc-slider-install
```

## CLI

```bash
ddc-slider status              # JSON for yorhabar (default, always exits 0)
ddc-slider                     # TTY: same three-row panel as the popup
ddc-slider popup               # native overlay (bar click)
ddc-slider up / down / set 50
ddc-slider detect
```

## yorhabar

```toml
[[custom]]
name = "brightness"
exec = "~/.cargo/bin/ddc-slider status"
interval = 0
signal = 10
on_click = "~/.cargo/bin/ddc-slider popup"
on_scroll_up = "~/.cargo/bin/ddc-slider up"
on_scroll_down = "~/.cargo/bin/ddc-slider down"
```

| Action | Effect |
|--------|--------|
| Show | Icon + brightness % |
| Hover | Bordered tooltip |
| Click | Native overlay (closes when the pointer leaves it, or Escape) |
| Scroll | ±5 brightness |
