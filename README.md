# hows-it-lookin-out-there

A small Waybar weather widget that fetches current conditions from
[wttr.in](https://wttr.in) and emits a Waybar-compatible JSON line to stdout.

```
☀ 21°C
☂37% 14°C
```

Tooltip shows additional detail: condition, feels-like, humidity, precipitation, and location.

## Building

```sh
cargo build --release
```

The resulting binary at `target/release/hilot` is self-contained — copy it
wherever you like.

## Waybar setup

1. Copy `hilot` somewhere on your PATH, e.g. `~/.config/waybar/hilot`
2. Add the module to your Waybar config:

```jsonc
"custom/weather": {
    "exec": "~/.config/waybar/hilot",
    "return-type": "json",
    "interval": 1800,
    "tooltip": true
}
```

3. Add `"custom/weather"` to your `modules-left`, `modules-center`, or
   `modules-right` array.

By default wttr.in auto-detects your location. To override it:

```sh
export WEATHER_LOCATION="Amsterdam"
```

Set this in the environment Waybar is launched from (e.g. your `.profile` or
systemd user service override).

## Notes

This first version is built around my setup and isn't configurable beyond
`WEATHER_LOCATION` — the symbol set, rain threshold, temperature unit, and
output format are all hardcoded. Any of these would be straightforward to
expose as flags or a config file in a future version. The core fetch-and-format
logic is also not specific to Waybar; it could just as easily feed other status
bars (Polybar, i3status-rust, etc.) or be used as a library.
