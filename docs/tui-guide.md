# TUI Editor Guide

Bloop includes a terminal-based user interface built with ratatui for
composing, editing, and previewing music directly in the terminal.

## Launching

```bash
bloop                     # Launch with empty project
bloop song.bloop          # Load a .bloop file into the TUI
```

## Views

The TUI has 4 main views plus a help overlay, switched with number keys `1`-`4`:

| Key | View | Description |
|-----|------|-------------|
| `1` | Timeline | Overview of all tracks across time |
| `2` | Piano Roll | Note-by-note editing on a piano grid |
| `3` | Mixer | Volume levels for each track |
| `4` | Instrument Panel | Parameter editor with live preview |

## Keybindings

### Global

| Key | Action |
|-----|--------|
| `1` `2` `3` `4` | Switch view (Timeline / Piano Roll / Mixer / Instrument) |
| `?` | Toggle help overlay |
| `Space` | Play / Pause |
| `Ctrl+S` | Stop playback (saves preset in Instrument Panel) |
| `Ctrl+Q` / `q` | Quit |

### Timeline / Piano Roll

| Key | Action |
|-----|--------|
| `h` | Move left |
| `j` | Move down |
| `k` | Move up |
| `l` | Move right |
| `n` / `Enter` | Add note (Piano Roll) |
| `x` / `Del` | Delete note (Piano Roll) |

### Mixer

| Key | Action |
|-----|--------|
| `h` `l` | Select track (left / right) |
| `j` `k` | Adjust volume (down / up) |

### Instrument Panel

| Key | Action |
|-----|--------|
| `j` `k` | Select parameter (down / up) |
| `h` `l` | Fine adjust parameter value (1x step) |
| `H` `L` | Coarse adjust parameter value (10x step) |
| `r` | Reset parameter to default value |
| `p` | Preview sound (plays C4 note) |
| `Tab` / `Shift+Tab` | Switch to next / previous track |
| `Ctrl+S` | Save current parameters as a TOML preset file |

## Workflow

### Creating a new song

1. Launch `bloop` with no arguments
2. Use the **Timeline** view (`1`) to see the track layout
3. Switch to **Piano Roll** (`2`) to add notes with `n`/`Enter`
4. Navigate with `hjkl` (vim-style) to position notes
5. Delete notes with `x`/`Del`

### Adjusting instrument parameters

1. Switch to **Instrument Panel** (`4`)
2. Use `Tab`/`Shift+Tab` to select a track
3. Use `j`/`k` to navigate parameters
4. Use `h`/`l` for fine adjustments, `H`/`L` for coarse
5. Press `p` to preview the sound with current settings
6. Press `r` to reset a parameter to its default

### Mixing

1. Switch to **Mixer** view (`3`)
2. Use `h`/`l` to select a track
3. Use `j`/`k` to adjust volume levels

### Playback

1. Press `Space` to start playback from current position
2. Press `Space` again to pause
3. Press `Ctrl+S` to stop and reset to beginning

### Saving presets

In the Instrument Panel view:
1. Adjust parameters to your liking
2. Press `Ctrl+S` to save as a TOML preset file
3. The file is named `preset_<track>_<instrument>.toml`
