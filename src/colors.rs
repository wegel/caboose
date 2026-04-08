//! ANSI color helpers using the Catppuccin Mocha palette.
//!
//! All colored output flows through these helpers — no raw escape codes elsewhere.
//! Uses 24-bit (truecolor) escape sequences for exact Catppuccin Mocha colors.

#![allow(dead_code)]

// --- Catppuccin Mocha palette (RGB) ---

const RED: (u8, u8, u8) = (243, 139, 168);       // #f38ba8
const MAROON: (u8, u8, u8) = (235, 160, 172);     // #eba0ac
const PEACH: (u8, u8, u8) = (250, 179, 135);       // #fab387
const YELLOW: (u8, u8, u8) = (249, 226, 175);      // #f9e2af
const GREEN: (u8, u8, u8) = (166, 227, 161);       // #a6e3a1
const TEAL: (u8, u8, u8) = (148, 226, 213);        // #94e2d5
const SKY: (u8, u8, u8) = (137, 220, 235);         // #89dceb
const SAPPHIRE: (u8, u8, u8) = (116, 199, 236);    // #74c7ec
const BLUE: (u8, u8, u8) = (137, 180, 250);        // #89b4fa
const LAVENDER: (u8, u8, u8) = (180, 190, 254);    // #b4befe
const MAUVE: (u8, u8, u8) = (203, 166, 247);       // #cba6f7
const PINK: (u8, u8, u8) = (245, 194, 231);        // #f5c2e7
const TEXT: (u8, u8, u8) = (205, 214, 244);         // #cdd6f4
const SUBTEXT1: (u8, u8, u8) = (186, 194, 222);    // #bac2de
const SUBTEXT0: (u8, u8, u8) = (166, 173, 200);    // #a6adc8
const OVERLAY2: (u8, u8, u8) = (147, 153, 178);    // #9399b2
const OVERLAY1: (u8, u8, u8) = (127, 132, 156);    // #7f849c
const OVERLAY0: (u8, u8, u8) = (108, 112, 134);    // #6c7086
const SURFACE2: (u8, u8, u8) = (88, 91, 112);      // #585b70
const SURFACE1: (u8, u8, u8) = (69, 71, 90);       // #45475a
const SURFACE0: (u8, u8, u8) = (49, 50, 68);       // #313244
const BASE: (u8, u8, u8) = (30, 30, 46);           // #1e1e2e

// --- ANSI formatting ---

const RESET: &str = "\x1b[0m";
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const ITALIC: &str = "\x1b[3m";

// --- Color formatting helpers ---

fn fg(rgb: (u8, u8, u8), s: &str) -> String {
    format!("\x1b[38;2;{};{};{}m{s}{RESET}", rgb.0, rgb.1, rgb.2)
}

fn fg_bold(rgb: (u8, u8, u8), s: &str) -> String {
    format!("{BOLD}\x1b[38;2;{};{};{}m{s}{RESET}", rgb.0, rgb.1, rgb.2)
}

fn bg_fg(bg: (u8, u8, u8), fg_color: (u8, u8, u8), s: &str) -> String {
    format!(
        "\x1b[48;2;{};{};{}m\x1b[38;2;{};{};{}m{BOLD} {s} {RESET}",
        bg.0, bg.1, bg.2, fg_color.0, fg_color.1, fg_color.2,
    )
}

// --- Public helpers ---

/// Bold text in Mocha text color.
pub fn bold(s: &str) -> String {
    fg_bold(TEXT, s)
}

/// Dimmed text for secondary information.
pub fn dim(s: &str) -> String {
    fg(OVERLAY1, s)
}

/// Italic text.
pub fn italic(s: &str) -> String {
    format!("{ITALIC}{}{RESET}", fg(SUBTEXT0, s))
}

/// Green text for success.
pub fn ok(s: &str) -> String {
    fg(GREEN, s)
}

/// Yellow text for warnings.
pub fn warn(s: &str) -> String {
    fg(YELLOW, s)
}

/// Red text for errors.
pub fn err(s: &str) -> String {
    fg_bold(RED, s)
}

/// Blue text for info/metadata.
pub fn info(s: &str) -> String {
    fg(SAPPHIRE, s)
}

/// Lavender text for file paths.
pub fn path(s: &str) -> String {
    fg(LAVENDER, s)
}

/// Mauve text for thinking/process.
pub fn thinking(s: &str) -> String {
    fg(MAUVE, s)
}

/// Colored pill badge for severity labels.
pub fn pill(label: &str, severity: &str) -> String {
    let (bg_color, fg_color) = match severity.to_lowercase().as_str() {
        "critical" => (RED, BASE),
        "high" => (MAUVE, BASE),
        "med" => (PEACH, BASE),
        "low" => (BLUE, BASE),
        "nit" => (SURFACE2, SUBTEXT1),
        _ => (SURFACE1, SUBTEXT0),
    };
    bg_fg(bg_color, fg_color, label)
}

/// Rotating pass colors for quorum mode.
const PASS_COLORS: &[(u8, u8, u8)] = &[SAPPHIRE, MAUVE, PEACH, GREEN, PINK, TEAL, SKY, LAVENDER];

/// Get a distinct color for a quorum pass index.
pub fn pass_color(index: usize) -> (u8, u8, u8) {
    PASS_COLORS[index % PASS_COLORS.len()]
}

/// Color text with a specific RGB tuple.
pub fn rgb(color: (u8, u8, u8), s: &str) -> String {
    fg(color, s)
}

/// Severity icon with matching color.
pub fn severity_icon(severity: &str) -> String {
    let (icon, color) = match severity.to_lowercase().as_str() {
        "critical" => ("▲", RED),
        "high" => ("●", MAUVE),
        "med" => ("◆", PEACH),
        "low" => ("○", BLUE),
        "nit" => ("·", OVERLAY1),
        _ => ("?", OVERLAY0),
    };
    fg(color, icon)
}
