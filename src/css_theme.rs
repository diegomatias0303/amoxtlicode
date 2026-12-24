//! AmoxliCode v1.1 - Motor nativo de estilos y animaciones CSS en GPU.
//!
//! Permite diseñar toda la interfaz y sus animaciones usando archivos CSS
//! estándar (`:root` variables, `var(--x)`, `#hex`, `rgb()`, `rgba()`,
//! `linear-gradient(...)`, `border-radius`, `border`, `box-shadow`,
//! `transition` y `@keyframes` + `animation`) renderizados directamente en WGPU
//! sin Electron ni WebView.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Instant, SystemTime};

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CssPreset {
    #[default]
    AmoxliGlass,
    CyberNeon,
    CatppuccinMocha,
    TokyoNight,
    MinimalLight,
    CustomCss,
}

impl CssPreset {
    pub const ALL: [CssPreset; 6] = [
        CssPreset::AmoxliGlass,
        CssPreset::CyberNeon,
        CssPreset::CatppuccinMocha,
        CssPreset::TokyoNight,
        CssPreset::MinimalLight,
        CssPreset::CustomCss,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            CssPreset::AmoxliGlass => "Amoxli Glass (Moderno)",
            CssPreset::CyberNeon => "Cyber Neon (Fucsia & Morado)",
            CssPreset::CatppuccinMocha => "Catppuccin Mocha",
            CssPreset::TokyoNight => "Tokyo Night",
            CssPreset::MinimalLight => "Minimal Light (Claro)",
            CssPreset::CustomCss => "CSS Personalizado (theme.css)",
        }
    }

    #[allow(dead_code)]
    pub fn is_light(&self) -> bool {
        matches!(self, CssPreset::MinimalLight)
    }

    pub fn builtin_css(&self) -> &'static str {
        match self {
            CssPreset::AmoxliGlass | CssPreset::CustomCss => CSS_AMOXLI_GLASS,
            CssPreset::CyberNeon => CSS_CYBER_NEON,
            CssPreset::CatppuccinMocha => CSS_CATPPUCCIN_MOCHA,
            CssPreset::TokyoNight => CSS_TOKYO_NIGHT,
            CssPreset::MinimalLight => CSS_MINIMAL_LIGHT,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AnimKind {
    None,
    BorderFlow,
    PulseGlow,
    HueShift,
    Keyframes(usize),
}

#[derive(Clone, Debug)]
pub struct KeyframeTrack {
    pub name: String,
    pub colors: Vec<[f32; 3]>,
}

#[derive(Clone, Copy, Debug)]
pub struct BoxStyle {
    pub bg: [f32; 3],
    pub bg2: Option<[f32; 3]>,
    pub grad_angle: f32,
    pub fg: [u8; 3],
    pub opacity: f32,
    pub radius: f32,
    pub border_width: f32,
    pub border_color: [f32; 3],
    pub border_alpha: f32,
    pub shadow_blur: f32,
    pub shadow_color: [f32; 3],
    pub shadow_alpha: f32,
    pub anim: AnimKind,
    pub anim_duration: f32,
}

impl Default for BoxStyle {
    fn default() -> Self {
        Self {
            bg: [0.08, 0.09, 0.13],
            bg2: None,
            grad_angle: 135.0,
            fg: [224, 228, 240],
            opacity: 0.95,
            radius: 10.0,
            border_width: 1.0,
            border_color: [0.26, 0.30, 0.42],
            border_alpha: 0.75,
            shadow_blur: 14.0,
            shadow_color: [0.0, 0.0, 0.0],
            shadow_alpha: 0.55,
            anim: AnimKind::None,
            anim_duration: 4.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CssTheme {
    pub preset: CssPreset,
    pub is_light: bool,
    pub accent: [f32; 3],
    pub accent2: [f32; 3],
    pub editor: BoxStyle,
    pub topbar: BoxStyle,
    pub topbar_hover: BoxStyle,
    pub lang_badge: BoxStyle,
    pub tabbar: BoxStyle,
    pub tab: BoxStyle,
    pub tab_active: BoxStyle,
    pub menu: BoxStyle,
    pub menu_item_hover: BoxStyle,
    pub panel: BoxStyle,
    pub prompt: BoxStyle,
    pub popup: BoxStyle,
    pub tooltip: BoxStyle,
    pub terminal: BoxStyle,
    pub file_tree: BoxStyle,
    pub file_item_hover: BoxStyle,
    pub scrollbar: BoxStyle,
    pub cursor: BoxStyle,
    pub selection_color: [f32; 3],
    pub selection_alpha: f32,
    pub menu_transition_secs: f32,
    pub syntax: HashMap<String, [u8; 3]>,
    pub keyframes: Vec<KeyframeTrack>,
    last_mtime: Option<SystemTime>,
    last_poll: Instant,
}

impl CssTheme {
    pub fn from_preset(preset: CssPreset) -> Self {
        if preset == CssPreset::CustomCss {
            let path = Self::user_css_path();
            if !path.exists() {
                let _ = Self::write_template_from(CssPreset::CyberNeon);
            }
            if let Ok(css) = std::fs::read_to_string(&path) {
                let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
                let mut t = Self::parse(&css, preset);
                t.last_mtime = mtime;
                return t;
            }
        }
        Self::parse(preset.builtin_css(), preset)
    }

    pub fn user_css_path() -> PathBuf {
        #[cfg(target_os = "windows")]
        {
            if let Ok(appdata) = std::env::var("APPDATA") {
                let dir = PathBuf::from(appdata).join("amoxlicode");
                let _ = std::fs::create_dir_all(&dir);
                return dir.join("theme.css");
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
                let dir = PathBuf::from(xdg).join("amoxlicode");
                let _ = std::fs::create_dir_all(&dir);
                return dir.join("theme.css");
            }
            if let Ok(home) = std::env::var("HOME") {
                let dir = PathBuf::from(home).join(".config").join("amoxlicode");
                let _ = std::fs::create_dir_all(&dir);
                return dir.join("theme.css");
            }
        }
        PathBuf::from("theme.css")
    }

    pub fn write_template_from(base: CssPreset) -> std::io::Result<PathBuf> {
        let path = Self::user_css_path();
        let src = if base == CssPreset::CustomCss {
            CSS_CYBER_NEON
        } else {
            base.builtin_css()
        };
        let content = format!("{CSS_USER_HEADER}\n{src}");
        std::fs::write(&path, content)?;
        Ok(path)
    }

    /// Revisa cada ~400ms si `theme.css` cambió en disco para aplicar Hot-Reload.
    pub fn poll_hot_reload(&mut self) -> bool {
        if self.preset != CssPreset::CustomCss {
            return false;
        }
        if self.last_poll.elapsed().as_millis() < 400 {
            return false;
        }
        self.last_poll = Instant::now();
        let path = Self::user_css_path();
        let Ok(meta) = std::fs::metadata(&path) else {
            return false;
        };
        let Ok(mtime) = meta.modified() else {
            return false;
        };
        if self.last_mtime != Some(mtime) {
            return self.force_reload_custom();
        }
        false
    }

    pub fn force_reload_custom(&mut self) -> bool {
        let path = Self::user_css_path();
        let Ok(css) = std::fs::read_to_string(&path) else {
            return false;
        };
        let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let mut parsed = Self::parse(&css, CssPreset::CustomCss);
        parsed.last_mtime = mtime;
        *self = parsed;
        true
    }

    pub fn has_continuous_animation(&self) -> bool {
        [
            &self.menu,
            &self.topbar,
            &self.tab_active,
            &self.panel,
            &self.prompt,
            &self.popup,
            &self.file_tree,
            &self.cursor,
        ]
        .iter()
        .any(|b| b.anim != AnimKind::None)
    }

    /// Evalúa color de borde/halo animado en tiempo `t` (segundos).
    pub fn animated_border_color(&self, style: &BoxStyle, t: f32, phase: f32) -> [f32; 3] {
        let dur = style.anim_duration.max(0.4);
        let p = ((t / dur) + phase).fract();
        match style.anim {
            AnimKind::None => style.border_color,
            AnimKind::BorderFlow => {
                let stops = [self.accent, self.accent2, style.border_color, self.accent];
                sample_stops(&stops, p)
            }
            AnimKind::PulseGlow => {
                let wave = 0.5 + 0.5 * (p * std::f32::consts::TAU).sin();
                lerp3(style.border_color, self.accent, wave)
            }
            AnimKind::HueShift => crate::color::chroma_rgb_f32(t * (3.0 / dur), phase * 10.0),
            AnimKind::Keyframes(idx) => {
                if let Some(track) = self.keyframes.get(idx) {
                    if !track.colors.is_empty() {
                        return sample_stops(&track.colors, p);
                    }
                }
                style.border_color
            }
        }
    }

    pub fn animated_accent(&self, t: f32) -> [f32; 3] {
        if self.topbar.anim != AnimKind::None {
            self.animated_border_color(&self.topbar, t, 0.0)
        } else {
            self.accent
        }
    }

    pub fn syntax_color(&self, scope: &str) -> Option<[u8; 3]> {
        if let Some(&c) = self.syntax.get(scope) {
            return Some(c);
        }
        let base = scope.split('.').next().unwrap_or(scope);
        self.syntax.get(base).copied()
    }

    pub fn parse(css: &str, preset: CssPreset) -> Self {
        let clean = strip_css_comments(css);
        let mut vars: HashMap<String, String> = HashMap::new();
        let mut keyframes: Vec<KeyframeTrack> = Vec::new();
        let mut rules: Vec<(Vec<String>, Vec<(String, String)>)> = Vec::new();

        // Parseo ligero por bloques `{ ... }` (soporta @keyframes anidados)
        let bytes = clean.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= bytes.len() {
                break;
            }
            let head_start = i;
            while i < bytes.len() && bytes[i] != b'{' {
                i += 1;
            }
            if i >= bytes.len() {
                break;
            }
            let header = clean[head_start..i].trim();
            i += 1; // saltar '{'
            let body_start = i;
            let mut depth = 1usize;
            while i < bytes.len() && depth > 0 {
                if bytes[i] == b'{' {
                    depth += 1;
                } else if bytes[i] == b'}' {
                    depth -= 1;
                }
                i += 1;
            }
            let body_end = i.saturating_sub(1);
            let body = &clean[body_start..body_end];

            if let Some(kf_name) = header.strip_prefix("@keyframes") {
                let name = kf_name.trim().to_string();
                let colors = parse_keyframe_colors(body, &vars);
                if !name.is_empty() && !colors.is_empty() {
                    keyframes.push(KeyframeTrack { name, colors });
                }
            } else {
                let props = parse_declarations(body);
                for (k, v) in &props {
                    if k.starts_with("--") {
                        vars.insert(k.clone(), v.clone());
                    }
                }
                let selectors: Vec<String> = header
                    .split(',')
                    .map(|s| s.trim().to_lowercase())
                    .filter(|s| !s.is_empty())
                    .collect();
                rules.push((selectors, props));
            }
        }

        // Segunda pasada para keyframes que usaban variables definidas en :root
        let mut i2 = 0;
        let mut kf_rebuilt = Vec::new();
        while i2 < bytes.len() {
            while i2 < bytes.len() && bytes[i2].is_ascii_whitespace() {
                i2 += 1;
            }
            if i2 >= bytes.len() {
                break;
            }
            let hs = i2;
            while i2 < bytes.len() && bytes[i2] != b'{' {
                i2 += 1;
            }
            if i2 >= bytes.len() {
                break;
            }
            let header = clean[hs..i2].trim();
            i2 += 1;
            let bs = i2;
            let mut depth = 1usize;
            while i2 < bytes.len() && depth > 0 {
                if bytes[i2] == b'{' {
                    depth += 1;
                } else if bytes[i2] == b'}' {
                    depth -= 1;
                }
                i2 += 1;
            }
            let body = &clean[bs..i2.saturating_sub(1)];
            if let Some(kf_name) = header.strip_prefix("@keyframes") {
                let name = kf_name.trim().to_string();
                let colors = parse_keyframe_colors(body, &vars);
                if !name.is_empty() && !colors.is_empty() {
                    kf_rebuilt.push(KeyframeTrack { name, colors });
                }
            }
        }
        if !kf_rebuilt.is_empty() {
            keyframes = kf_rebuilt;
        }

        let accent = resolve_var("--accent", &vars)
            .and_then(|v| parse_css_color(&v))
            .map(|(rgb, _)| rgb)
            .unwrap_or([0.38, 0.68, 0.98]);
        let accent2 = resolve_var("--accent-2", &vars)
            .and_then(|v| parse_css_color(&v))
            .map(|(rgb, _)| rgb)
            .unwrap_or(accent);

        let mut theme = Self {
            preset,
            is_light: false,
            accent,
            accent2,
            editor: BoxStyle {
                bg: [0.055, 0.063, 0.090],
                fg: [224, 228, 240],
                opacity: 0.88,
                radius: 0.0,
                border_width: 0.0,
                shadow_blur: 0.0,
                ..BoxStyle::default()
            },
            topbar: BoxStyle {
                bg: [0.075, 0.085, 0.120],
                fg: [224, 228, 240],
                opacity: 0.96,
                radius: 0.0,
                border_width: 0.0,
                shadow_blur: 0.0,
                ..BoxStyle::default()
            },
            topbar_hover: BoxStyle {
                bg: [0.16, 0.18, 0.25],
                opacity: 0.92,
                radius: 7.0,
                border_width: 0.0,
                shadow_blur: 0.0,
                ..BoxStyle::default()
            },
            lang_badge: BoxStyle {
                bg: [0.13, 0.15, 0.22],
                opacity: 0.95,
                radius: 8.0,
                border_width: 1.0,
                border_color: accent,
                border_alpha: 0.55,
                shadow_blur: 0.0,
                ..BoxStyle::default()
            },
            tabbar: BoxStyle {
                bg: [0.063, 0.070, 0.100],
                opacity: 0.96,
                radius: 0.0,
                border_width: 0.0,
                shadow_blur: 0.0,
                ..BoxStyle::default()
            },
            tab: BoxStyle {
                bg: [0.085, 0.095, 0.135],
                opacity: 0.85,
                radius: 7.0,
                border_width: 0.0,
                shadow_blur: 0.0,
                ..BoxStyle::default()
            },
            tab_active: BoxStyle {
                bg: [0.14, 0.16, 0.23],
                opacity: 0.98,
                radius: 8.0,
                border_width: 1.0,
                border_color: accent,
                border_alpha: 0.65,
                shadow_blur: 8.0,
                shadow_color: accent,
                shadow_alpha: 0.20,
                ..BoxStyle::default()
            },
            menu: BoxStyle {
                bg: [0.085, 0.095, 0.138],
                opacity: 0.97,
                radius: 11.0,
                border_width: 1.2,
                border_color: [0.28, 0.33, 0.46],
                border_alpha: 0.85,
                shadow_blur: 18.0,
                shadow_color: [0.0, 0.0, 0.0],
                shadow_alpha: 0.62,
                ..BoxStyle::default()
            },
            menu_item_hover: BoxStyle {
                bg: [0.18, 0.21, 0.30],
                opacity: 0.95,
                radius: 7.0,
                border_width: 0.0,
                shadow_blur: 0.0,
                ..BoxStyle::default()
            },
            panel: BoxStyle {
                bg: [0.080, 0.090, 0.130],
                opacity: 0.97,
                radius: 12.0,
                border_width: 1.2,
                border_color: [0.28, 0.33, 0.46],
                border_alpha: 0.85,
                shadow_blur: 20.0,
                shadow_color: [0.0, 0.0, 0.0],
                shadow_alpha: 0.65,
                ..BoxStyle::default()
            },
            prompt: BoxStyle {
                bg: [0.085, 0.095, 0.138],
                opacity: 0.98,
                radius: 12.0,
                border_width: 1.4,
                border_color: accent,
                border_alpha: 0.80,
                shadow_blur: 22.0,
                shadow_color: [0.0, 0.0, 0.0],
                shadow_alpha: 0.68,
                ..BoxStyle::default()
            },
            popup: BoxStyle {
                bg: [0.085, 0.095, 0.138],
                opacity: 0.97,
                radius: 10.0,
                border_width: 1.0,
                border_color: [0.28, 0.33, 0.46],
                border_alpha: 0.85,
                shadow_blur: 16.0,
                shadow_color: [0.0, 0.0, 0.0],
                shadow_alpha: 0.58,
                ..BoxStyle::default()
            },
            tooltip: BoxStyle {
                bg: [0.07, 0.08, 0.12],
                opacity: 0.96,
                radius: 9.0,
                border_width: 1.0,
                border_color: accent,
                border_alpha: 0.6,
                shadow_blur: 12.0,
                ..BoxStyle::default()
            },
            terminal: BoxStyle {
                bg: [0.055, 0.062, 0.088],
                opacity: 0.94,
                radius: 10.0,
                border_width: 1.0,
                border_color: accent,
                border_alpha: 0.55,
                shadow_blur: 14.0,
                ..BoxStyle::default()
            },
            file_tree: BoxStyle {
                bg: [0.070, 0.078, 0.112],
                opacity: 0.96,
                radius: 11.0,
                border_width: 1.0,
                border_color: [0.24, 0.28, 0.40],
                border_alpha: 0.75,
                shadow_blur: 16.0,
                shadow_color: [0.0, 0.0, 0.0],
                shadow_alpha: 0.50,
                ..BoxStyle::default()
            },
            file_item_hover: BoxStyle {
                bg: [0.16, 0.19, 0.28],
                opacity: 0.92,
                radius: 6.0,
                border_width: 0.0,
                shadow_blur: 0.0,
                ..BoxStyle::default()
            },
            scrollbar: BoxStyle {
                bg: accent,
                opacity: 0.72,
                radius: 5.0,
                border_width: 0.0,
                shadow_blur: 0.0,
                ..BoxStyle::default()
            },
            cursor: BoxStyle {
                bg: accent,
                opacity: 1.0,
                radius: 1.5,
                border_width: 0.0,
                shadow_blur: 0.0,
                ..BoxStyle::default()
            },
            selection_color: accent,
            selection_alpha: 0.28,
            menu_transition_secs: 0.14,
            syntax: default_syntax_map(),
            keyframes,
            last_mtime: None,
            last_poll: Instant::now(),
        };

        for (selectors, props) in &rules {
            for sel in selectors {
                match sel.as_str() {
                    ":root" | "body" | ".window" | ".editor" => {
                        apply_box_props(&mut theme.editor, props, &vars, &theme.keyframes);
                    }
                    ".topbar" | ".menubar" => {
                        apply_box_props(&mut theme.topbar, props, &vars, &theme.keyframes);
                    }
                    ".topbar-item:hover" | ".menubar-item:hover" => {
                        apply_box_props(&mut theme.topbar_hover, props, &vars, &theme.keyframes);
                    }
                    ".lang-badge" | ".badge" => {
                        apply_box_props(&mut theme.lang_badge, props, &vars, &theme.keyframes);
                    }
                    ".tabbar" => {
                        apply_box_props(&mut theme.tabbar, props, &vars, &theme.keyframes);
                    }
                    ".tab" => {
                        apply_box_props(&mut theme.tab, props, &vars, &theme.keyframes);
                    }
                    ".tab.active" | ".tab:active" => {
                        apply_box_props(&mut theme.tab_active, props, &vars, &theme.keyframes);
                    }
                    ".menu" | ".dropdown" => {
                        apply_box_props(&mut theme.menu, props, &vars, &theme.keyframes);
                        for (k, raw_v) in props {
                            if k == "transition" || k == "transition-duration" {
                                let v = expand_vars(raw_v, &vars);
                                if let Some(sec) = parse_time_secs(&v) {
                                    theme.menu_transition_secs = sec.clamp(0.0, 0.8);
                                }
                            }
                        }
                    }
                    ".menu-item:hover" | ".dropdown-item:hover" => {
                        apply_box_props(&mut theme.menu_item_hover, props, &vars, &theme.keyframes);
                    }
                    ".panel" | ".settings-panel" => {
                        apply_box_props(&mut theme.panel, props, &vars, &theme.keyframes);
                    }
                    ".prompt" | ".modal" => {
                        apply_box_props(&mut theme.prompt, props, &vars, &theme.keyframes);
                    }
                    ".popup" | ".autocomplete" => {
                        apply_box_props(&mut theme.popup, props, &vars, &theme.keyframes);
                    }
                    ".tooltip" => {
                        apply_box_props(&mut theme.tooltip, props, &vars, &theme.keyframes);
                    }
                    ".terminal" => {
                        apply_box_props(&mut theme.terminal, props, &vars, &theme.keyframes);
                    }
                    ".file-tree" | ".explorer" | ".sidebar" => {
                        apply_box_props(&mut theme.file_tree, props, &vars, &theme.keyframes);
                    }
                    ".file-item:hover" | ".explorer-item:hover" => {
                        apply_box_props(&mut theme.file_item_hover, props, &vars, &theme.keyframes);
                    }
                    ".scrollbar" => {
                        apply_box_props(&mut theme.scrollbar, props, &vars, &theme.keyframes);
                    }
                    ".cursor" => {
                        apply_box_props(&mut theme.cursor, props, &vars, &theme.keyframes);
                    }
                    ".selection" => {
                        let mut tmp = BoxStyle {
                            bg: theme.selection_color,
                            opacity: theme.selection_alpha,
                            ..BoxStyle::default()
                        };
                        apply_box_props(&mut tmp, props, &vars, &theme.keyframes);
                        theme.selection_color = tmp.bg;
                        theme.selection_alpha = tmp.opacity;
                    }
                    s if s.starts_with(".syntax-") => {
                        let scope = s.trim_start_matches(".syntax-");
                        for (k, raw_v) in props {
                            if k == "color" {
                                let v = expand_vars(raw_v, &vars);
                                if let Some((rgb, _)) = parse_css_color(&v) {
                                    theme.syntax.insert(scope.to_string(), f32_to_u8(rgb));
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        let lum = 0.2126 * theme.editor.bg[0]
            + 0.7152 * theme.editor.bg[1]
            + 0.0722 * theme.editor.bg[2];
        theme.is_light = lum > 0.55;
        theme
    }
}

fn default_syntax_map() -> HashMap<String, [u8; 3]> {
    let mut m = HashMap::new();
    m.insert("keyword".into(), [198, 120, 221]);
    m.insert("string".into(), [152, 195, 121]);
    m.insert("comment".into(), [125, 134, 156]);
    m.insert("number".into(), [209, 154, 102]);
    m.insert("constant".into(), [209, 154, 102]);
    m.insert("function".into(), [97, 175, 239]);
    m.insert("constructor".into(), [97, 175, 239]);
    m.insert("type".into(), [229, 192, 123]);
    m.insert("operator".into(), [86, 182, 194]);
    m.insert("tag".into(), [224, 108, 117]);
    m.insert("attribute".into(), [209, 154, 102]);
    m.insert("property".into(), [209, 154, 102]);
    m.insert("variable".into(), [224, 228, 240]);
    m.insert("punctuation".into(), [171, 178, 191]);
    m
}

fn f32_to_u8(c: [f32; 3]) -> [u8; 3] {
    [
        (c[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[2].clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn sample_stops(stops: &[[f32; 3]], p: f32) -> [f32; 3] {
    if stops.is_empty() {
        return [1.0, 1.0, 1.0];
    }
    if stops.len() == 1 {
        return stops[0];
    }
    let scaled = p.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
    let idx = (scaled.floor() as usize).min(stops.len() - 2);
    let frac = scaled - idx as f32;
    lerp3(stops[idx], stops[idx + 1], frac)
}

fn strip_css_comments(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i += 2;
        } else {
            out.push(bytes[i] as char);
            i += 1;
        }
    }
    out
}

fn parse_declarations(body: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for part in body.split(';') {
        let part = part.trim();
        if let Some((k, v)) = part.split_once(':') {
            let key = k.trim().to_lowercase();
            let val = v.trim().to_string();
            if !key.is_empty() && !val.is_empty() {
                out.push((key, val));
            }
        }
    }
    out
}

fn resolve_var(name: &str, vars: &HashMap<String, String>) -> Option<String> {
    let raw = vars.get(name)?;
    Some(expand_vars(raw, vars))
}

fn expand_vars(input: &str, vars: &HashMap<String, String>) -> String {
    let mut cur = input.trim().to_string();
    for _ in 0..5 {
        let Some(start) = cur.find("var(") else {
            break;
        };
        let rest = &cur[start + 4..];
        let Some(end_rel) = rest.find(')') else {
            break;
        };
        let inside = &rest[..end_rel];
        let (var_name, fallback) = match inside.split_once(',') {
            Some((n, fb)) => (n.trim(), Some(fb.trim())),
            None => (inside.trim(), None),
        };
        let replacement = vars
            .get(var_name)
            .map(|s| s.as_str())
            .or(fallback)
            .unwrap_or("");
        cur = format!("{}{}{}", &cur[..start], replacement, &rest[end_rel + 1..]);
    }
    cur
}

fn parse_px(val: &str) -> Option<f32> {
    let token = val.split_whitespace().next()?.trim_end_matches("px");
    token.parse::<f32>().ok()
}

fn parse_time_secs(val: &str) -> Option<f32> {
    for tok in val.split_whitespace() {
        if let Some(ms) = tok.strip_suffix("ms") {
            if let Ok(v) = ms.parse::<f32>() {
                return Some(v / 1000.0);
            }
        } else if let Some(s) = tok.strip_suffix('s') {
            if let Ok(v) = s.parse::<f32>() {
                return Some(v);
            }
        }
    }
    None
}

fn parse_css_color(val: &str) -> Option<([f32; 3], f32)> {
    let v = val.trim();
    if let Some(hex) = v.strip_prefix('#') {
        let hex = hex.trim();
        match hex.len() {
            3 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                return Some(([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0], 1.0));
            }
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                return Some(([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0], 1.0));
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                return Some((
                    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0],
                    a as f32 / 255.0,
                ));
            }
            _ => return None,
        }
    }
    let lower = v.to_lowercase();
    if let Some(inner) = lower
        .strip_prefix("rgba(")
        .or_else(|| lower.strip_prefix("rgb("))
        .and_then(|s| s.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split([',', '/']).map(|p| p.trim()).collect();
        if parts.len() >= 3 {
            let parse_chan = |s: &str| -> Option<f32> {
                if let Some(pct) = s.strip_suffix('%') {
                    Some(pct.parse::<f32>().ok()? / 100.0)
                } else {
                    Some(s.parse::<f32>().ok()? / 255.0)
                }
            };
            let r = parse_chan(parts[0])?.clamp(0.0, 1.0);
            let g = parse_chan(parts[1])?.clamp(0.0, 1.0);
            let b = parse_chan(parts[2])?.clamp(0.0, 1.0);
            let a = if parts.len() >= 4 {
                if let Some(pct) = parts[3].strip_suffix('%') {
                    (pct.parse::<f32>().ok()? / 100.0).clamp(0.0, 1.0)
                } else {
                    parts[3].parse::<f32>().ok()?.clamp(0.0, 1.0)
                }
            } else {
                1.0
            };
            return Some(([r, g, b], a));
        }
    }
    None
}

fn parse_linear_gradient(val: &str) -> Option<(f32, [f32; 3], [f32; 3], f32)> {
    let lower = val.trim();
    let start = lower.to_lowercase().find("linear-gradient(")?;
    let inner = &lower[start + 16..];
    let end = inner.rfind(')')?;
    let content = &inner[..end];

    // Separar argumentos respetando paréntesis de rgba(...)
    let mut args = Vec::new();
    let mut depth = 0i32;
    let mut last = 0usize;
    for (idx, ch) in content.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                args.push(content[last..idx].trim());
                last = idx + 1;
            }
            _ => {}
        }
    }
    args.push(content[last..].trim());
    if args.len() < 2 {
        return None;
    }

    let mut angle = 135.0f32;
    let mut color_idx = 0usize;
    if let Some(deg) = args[0].strip_suffix("deg") {
        if let Ok(a) = deg.trim().parse::<f32>() {
            angle = a;
            color_idx = 1;
        }
    } else if args[0].starts_with("to ") {
        angle = match args[0] {
            "to right" => 0.0,
            "to bottom" => 90.0,
            "to left" => 180.0,
            "to top" => 270.0,
            _ => 135.0,
        };
        color_idx = 1;
    }

    if args.len() < color_idx + 2 {
        return None;
    }
    let first_tok = args[color_idx].split_whitespace().next().unwrap_or(args[color_idx]);
    let last_arg = args[args.len() - 1];
    let second_tok = if last_arg.contains('(') {
        last_arg.split(')').next().map(|s| format!("{s})")).unwrap_or_else(|| last_arg.to_string())
    } else {
        last_arg.split_whitespace().next().unwrap_or(last_arg).to_string()
    };

    let (c1, a1) = parse_css_color(first_tok)?;
    let (c2, a2) = parse_css_color(&second_tok)?;
    Some((angle, c1, c2, (a1 + a2) * 0.5))
}

fn parse_keyframe_colors(body: &str, vars: &HashMap<String, String>) -> Vec<[f32; 3]> {
    let mut colors = Vec::new();
    let bytes = body.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i] != b'{' {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        i += 1;
        let start = i;
        while i < bytes.len() && bytes[i] != b'}' {
            i += 1;
        }
        let step_body = &body[start..i.min(bytes.len())];
        i += 1;
        for (k, raw_v) in parse_declarations(step_body) {
            if k == "border-color" || k == "color" || k == "background" || k == "background-color" {
                let v = expand_vars(&raw_v, vars);
                if let Some((rgb, _)) = parse_css_color(&v) {
                    colors.push(rgb);
                    break;
                }
            }
        }
    }
    if colors.len() >= 2 && colors.first() != colors.last() {
        if let Some(&first) = colors.first() {
            colors.push(first);
        }
    }
    colors
}

fn apply_box_props(
    target: &mut BoxStyle,
    props: &[(String, String)],
    vars: &HashMap<String, String>,
    keyframes: &[KeyframeTrack],
) {
    for (k, raw_v) in props {
        let v = expand_vars(raw_v, vars);
        match k.as_str() {
            "background" | "background-color" => {
                if let Some((angle, c1, c2, a)) = parse_linear_gradient(&v) {
                    target.bg = c1;
                    target.bg2 = Some(c2);
                    target.grad_angle = angle;
                    if a < 0.999 {
                        target.opacity = a;
                    }
                } else if let Some((rgb, a)) = parse_css_color(&v) {
                    target.bg = rgb;
                    target.bg2 = None;
                    if v.trim_start().starts_with("rgba(") || v.trim_start().len() == 9 {
                        target.opacity = a;
                    }
                }
            }
            "color" => {
                if let Some((rgb, _)) = parse_css_color(&v) {
                    target.fg = f32_to_u8(rgb);
                }
            }
            "opacity" => {
                if let Ok(op) = v.trim().parse::<f32>() {
                    target.opacity = op.clamp(0.0, 1.0);
                }
            }
            "border-radius" => {
                if let Some(r) = parse_px(&v) {
                    target.radius = r.clamp(0.0, 40.0);
                }
            }
            "border-width" => {
                if let Some(w) = parse_px(&v) {
                    target.border_width = w.clamp(0.0, 8.0);
                }
            }
            "border-color" => {
                if let Some((rgb, a)) = parse_css_color(&v) {
                    target.border_color = rgb;
                    target.border_alpha = a;
                }
            }
            "border" => {
                if v.trim() == "none" || v.trim() == "0" {
                    target.border_width = 0.0;
                } else {
                    for tok in v.split_whitespace() {
                        if tok.ends_with("px") {
                            if let Some(w) = parse_px(tok) {
                                target.border_width = w.clamp(0.0, 8.0);
                            }
                        }
                    }
                    // Buscar color al final (hex o rgb/rgba)
                    if let Some(idx) = v.find('#').or_else(|| v.find("rgb")) {
                        if let Some((rgb, a)) = parse_css_color(&v[idx..]) {
                            target.border_color = rgb;
                            target.border_alpha = a;
                        }
                    }
                }
            }
            "box-shadow" => {
                if v.trim() == "none" {
                    target.shadow_blur = 0.0;
                    target.shadow_alpha = 0.0;
                } else {
                    let mut px_vals = Vec::new();
                    for tok in v.split_whitespace() {
                        if tok.ends_with("px") || tok == "0" {
                            if let Some(p) = parse_px(tok) {
                                px_vals.push(p);
                            }
                        }
                    }
                    // En CSS `offset-x offset-y blur-radius`: el 3er valor es blur
                    if let Some(&blur) = px_vals.get(2).or_else(|| px_vals.last()) {
                        target.shadow_blur = blur.clamp(0.0, 48.0);
                    }
                    if let Some(idx) = v.find('#').or_else(|| v.find("rgb")) {
                        if let Some((rgb, a)) = parse_css_color(&v[idx..]) {
                            target.shadow_color = rgb;
                            target.shadow_alpha = a;
                        }
                    }
                }
            }
            "animation" => {
                let v_low = v.to_lowercase();
                if v_low == "none" {
                    target.anim = AnimKind::None;
                } else {
                    if let Some(dur) = parse_time_secs(&v_low) {
                        target.anim_duration = dur.max(0.4);
                    }
                    let name = v_low.split_whitespace().next().unwrap_or("");
                    if let Some(idx) = keyframes.iter().position(|kf| kf.name.to_lowercase() == name) {
                        target.anim = AnimKind::Keyframes(idx);
                    } else if v_low.contains("flow") || v_low.contains("led") || v_low.contains("neon") {
                        target.anim = AnimKind::BorderFlow;
                    } else if v_low.contains("pulse") || v_low.contains("glow") {
                        target.anim = AnimKind::PulseGlow;
                    } else if v_low.contains("rainbow") || v_low.contains("chroma") || v_low.contains("hue") {
                        target.anim = AnimKind::HueShift;
                    }
                }
            }
            _ => {}
        }
    }
}

const CSS_USER_HEADER: &str = r#"/* =========================================================================
   AmoxliCode v1.1 — Hoja de Diseño e Interfaz CSS (Hot-Reload en vivo)
   -------------------------------------------------------------------------
   Guarda este archivo (Ctrl + S) y toda la interfaz cambiará al instante.
   Selectores disponibles:
     :root, .editor, .topbar, .topbar-item:hover, .lang-badge,
     .tabbar, .tab, .tab.active, .menu, .menu-item:hover,
     .panel, .prompt, .popup, .tooltip, .terminal,
     .file-tree, .file-item:hover, .scrollbar, .cursor, .selection,
     .syntax-keyword, .syntax-string, .syntax-comment, .syntax-number,
     .syntax-function, .syntax-type, .syntax-operator, .syntax-tag
   ========================================================================= */"#;

pub const CSS_AMOXLI_GLASS: &str = r#"
:root {
    --bg: #0d1017;
    --surface: #131722;
    --surface-elevated: #171c2b;
    --accent: #5ccfe6;
    --accent-2: #8b7cf6;
    --text: #e4e8f4;
    --border: rgba(110, 128, 175, 0.42);
}

.editor {
    background: var(--bg);
    color: var(--text);
    opacity: 0.88;
}

.topbar {
    background: linear-gradient(90deg, #10141f, #151a28);
    opacity: 0.96;
}

.topbar-item:hover {
    background: rgba(92, 207, 230, 0.16);
    border-radius: 7px;
}

.lang-badge {
    background: rgba(92, 207, 230, 0.12);
    border: 1px solid rgba(92, 207, 230, 0.50);
    border-radius: 8px;
}

.tabbar {
    background: #0b0e15;
    opacity: 0.96;
}

.tab {
    background: #111520;
    border-radius: 7px;
}

.tab.active {
    background: linear-gradient(180deg, #1a2133, #131826);
    border: 1px solid rgba(92, 207, 230, 0.55);
    border-radius: 8px;
    box-shadow: 0 4px 12px rgba(92, 207, 230, 0.18);
}

.menu {
    background: rgba(20, 25, 38, 0.96);
    border: 1px solid var(--border);
    border-radius: 11px;
    box-shadow: 0 10px 24px rgba(0, 0, 0, 0.65);
    transition: 140ms;
}

.menu-item:hover {
    background: linear-gradient(90deg, rgba(92, 207, 230, 0.22), rgba(139, 124, 246, 0.16));
    border-radius: 7px;
}

.panel, .prompt, .popup {
    background: rgba(19, 24, 36, 0.97);
    border: 1px solid var(--border);
    border-radius: 12px;
    box-shadow: 0 12px 26px rgba(0, 0, 0, 0.68);
}

.file-tree {
    background: rgba(15, 19, 29, 0.96);
    border: 1px solid var(--border);
    border-radius: 10px;
    box-shadow: 0 8px 20px rgba(0, 0, 0, 0.50);
}

.file-item:hover {
    background: rgba(92, 207, 230, 0.16);
    border-radius: 6px;
}

.cursor {
    background: var(--accent);
    border-radius: 2px;
}

.selection {
    background: rgba(92, 207, 230, 0.26);
}

.syntax-keyword   { color: #c792ea; }
.syntax-string    { color: #bae67e; }
.syntax-comment   { color: #6c7a96; }
.syntax-number    { color: #ffae57; }
.syntax-function  { color: #5ccfe6; }
.syntax-type      { color: #ffd580; }
.syntax-operator  { color: #89ddff; }
.syntax-tag       { color: #f07178; }
.syntax-attribute { color: #ffcb6b; }
"#;

pub const CSS_CYBER_NEON: &str = r#"
:root {
    --bg: #100918;
    --surface: #1a0f26;
    --accent: #ff2a85;
    --accent-2: #9d4edd;
    --pastel: #ffc2e8;
    --text: #f6e9fa;
}

@keyframes led-strip {
    0%   { border-color: #9d4edd; }
    33%  { border-color: #ff2a85; }
    66%  { border-color: #ffc2e8; }
    100% { border-color: #9d4edd; }
}

.editor {
    background: var(--bg);
    color: var(--text);
    opacity: 0.88;
}

.topbar {
    background: linear-gradient(90deg, #170b24, #241033);
    opacity: 0.96;
    animation: led-strip 7s linear infinite;
}

.topbar-item:hover {
    background: rgba(255, 42, 133, 0.22);
    border-radius: 8px;
}

.lang-badge {
    background: rgba(157, 78, 221, 0.22);
    border: 1px solid #ff2a85;
    border-radius: 9px;
}

.tabbar {
    background: #12081c;
    opacity: 0.96;
}

.tab {
    background: #190d26;
    border-radius: 8px;
}

.tab.active {
    background: linear-gradient(135deg, #2d1442, #3d1635);
    border: 1.5px solid #ff2a85;
    border-radius: 9px;
    box-shadow: 0 4px 14px rgba(255, 42, 133, 0.35);
    animation: led-strip 7s linear infinite;
}

.menu {
    background: rgba(24, 12, 36, 0.96);
    border: 1.5px solid #ff2a85;
    border-radius: 12px;
    box-shadow: 0 10px 26px rgba(217, 70, 239, 0.42);
    transition: 150ms;
    animation: led-strip 7s linear infinite;
}

.menu-item:hover {
    background: linear-gradient(90deg, rgba(255, 42, 133, 0.30), rgba(157, 78, 221, 0.24));
    border-radius: 8px;
}

.panel, .prompt, .popup {
    background: rgba(24, 12, 36, 0.97);
    border: 1.5px solid #d946ef;
    border-radius: 13px;
    box-shadow: 0 12px 28px rgba(217, 70, 239, 0.38);
    animation: led-strip 7s linear infinite;
}

.file-tree {
    background: rgba(20, 10, 30, 0.96);
    border: 1.2px solid rgba(255, 112, 217, 0.55);
    border-radius: 11px;
    box-shadow: 0 8px 22px rgba(157, 78, 221, 0.30);
}

.file-item:hover {
    background: rgba(255, 42, 133, 0.22);
    border-radius: 7px;
}

.cursor {
    background: #ff70d9;
    border-radius: 2px;
}

.selection {
    background: rgba(255, 42, 133, 0.30);
}

.syntax-keyword   { color: #ff5ca8; }
.syntax-string    { color: #ffc2e8; }
.syntax-comment   { color: #8c6ba3; }
.syntax-number    { color: #f792ff; }
.syntax-function  { color: #c77dff; }
.syntax-type      { color: #ff9ebb; }
.syntax-operator  { color: #ff70d9; }
.syntax-tag       { color: #ff2a85; }
.syntax-attribute { color: #e0aaff; }
"#;

pub const CSS_CATPPUCCIN_MOCHA: &str = r#"
:root {
    --bg: #1e1e2e;
    --surface: #181825;
    --accent: #cba6f7;
    --accent-2: #f5c2e7;
    --text: #cdd6f4;
}

.editor { background: var(--bg); color: var(--text); opacity: 0.92; }
.topbar { background: #11111b; opacity: 0.97; }
.topbar-item:hover { background: rgba(203, 166, 247, 0.18); border-radius: 8px; }
.lang-badge { background: rgba(203, 166, 247, 0.15); border: 1px solid #cba6f7; border-radius: 8px; }
.tabbar { background: #181825; opacity: 0.97; }
.tab { background: #1e1e2e; border-radius: 7px; }
.tab.active {
    background: #313244;
    border: 1px solid rgba(203, 166, 247, 0.65);
    border-radius: 8px;
}
.menu, .panel, .prompt, .popup {
    background: rgba(24, 24, 37, 0.97);
    border: 1px solid rgba(203, 166, 247, 0.40);
    border-radius: 12px;
    box-shadow: 0 10px 24px rgba(0, 0, 0, 0.60);
    transition: 140ms;
}
.menu-item:hover, .file-item:hover {
    background: rgba(203, 166, 247, 0.22);
    border-radius: 7px;
}
.file-tree {
    background: rgba(24, 24, 37, 0.96);
    border: 1px solid rgba(203, 166, 247, 0.32);
    border-radius: 11px;
}
.cursor { background: #f5e0dc; border-radius: 2px; }
.selection { background: rgba(203, 166, 247, 0.26); }

.syntax-keyword   { color: #cba6f7; }
.syntax-string    { color: #a6e3a1; }
.syntax-comment   { color: #6c7086; }
.syntax-number    { color: #fab387; }
.syntax-function  { color: #89b4fa; }
.syntax-type      { color: #f9e2af; }
.syntax-operator  { color: #89dceb; }
.syntax-tag       { color: #f38ba8; }
.syntax-attribute { color: #f9e2af; }
"#;

pub const CSS_TOKYO_NIGHT: &str = r#"
:root {
    --bg: #1a1b26;
    --accent: #7aa2f7;
    --accent-2: #bb9af7;
    --text: #c0caf5;
}

.editor { background: var(--bg); color: var(--text); opacity: 0.90; }
.topbar { background: linear-gradient(90deg, #16161e, #1f2335); opacity: 0.97; }
.topbar-item:hover { background: rgba(122, 162, 247, 0.18); border-radius: 7px; }
.lang-badge { background: rgba(122, 162, 247, 0.15); border: 1px solid #7aa2f7; border-radius: 8px; }
.tabbar { background: #16161e; opacity: 0.97; }
.tab { background: #1a1b26; border-radius: 7px; }
.tab.active {
    background: #24283b;
    border: 1px solid rgba(122, 162, 247, 0.65);
    border-radius: 8px;
    box-shadow: 0 4px 12px rgba(122, 162, 247, 0.22);
}
.menu, .panel, .prompt, .popup {
    background: rgba(22, 22, 30, 0.97);
    border: 1px solid rgba(122, 162, 247, 0.38);
    border-radius: 11px;
    box-shadow: 0 10px 24px rgba(0, 0, 0, 0.65);
    transition: 140ms;
}
.menu-item:hover, .file-item:hover {
    background: linear-gradient(90deg, rgba(122, 162, 247, 0.24), rgba(187, 154, 247, 0.18));
    border-radius: 7px;
}
.file-tree {
    background: rgba(22, 22, 30, 0.96);
    border: 1px solid rgba(122, 162, 247, 0.30);
    border-radius: 10px;
}
.cursor { background: #7dcfff; border-radius: 2px; }
.selection { background: rgba(122, 162, 247, 0.28); }

.syntax-keyword   { color: #bb9af7; }
.syntax-string    { color: #9ece6a; }
.syntax-comment   { color: #565f89; }
.syntax-number    { color: #ff9e64; }
.syntax-function  { color: #7aa2f7; }
.syntax-type      { color: #2ac3de; }
.syntax-operator  { color: #89ddff; }
.syntax-tag       { color: #f7768e; }
.syntax-attribute { color: #e0af68; }
"#;

pub const CSS_MINIMAL_LIGHT: &str = r#"
:root {
    --bg: #f7f8fc;
    --accent: #4f46e5;
    --accent-2: #ec4899;
    --text: #1e293b;
}

.editor { background: var(--bg); color: var(--text); opacity: 0.96; }
.topbar { background: #eef1f8; color: #1e293b; opacity: 0.98; }
.topbar-item:hover { background: rgba(79, 70, 229, 0.12); border-radius: 7px; }
.lang-badge { background: rgba(79, 70, 229, 0.10); border: 1px solid rgba(79, 70, 229, 0.45); border-radius: 8px; }
.tabbar { background: #e5e9f2; opacity: 0.98; }
.tab { background: #edf0f7; border-radius: 7px; }
.tab.active {
    background: #ffffff;
    border: 1px solid rgba(79, 70, 229, 0.45);
    border-radius: 8px;
    box-shadow: 0 3px 10px rgba(15, 23, 42, 0.08);
}
.menu, .panel, .prompt, .popup {
    background: rgba(255, 255, 255, 0.98);
    color: #1e293b;
    border: 1px solid rgba(148, 163, 184, 0.45);
    border-radius: 11px;
    box-shadow: 0 10px 24px rgba(15, 23, 42, 0.16);
    transition: 130ms;
}
.menu-item:hover, .file-item:hover {
    background: rgba(79, 70, 229, 0.12);
    border-radius: 7px;
}
.file-tree {
    background: rgba(248, 250, 253, 0.98);
    border: 1px solid rgba(148, 163, 184, 0.40);
    border-radius: 10px;
    box-shadow: 0 6px 16px rgba(15, 23, 42, 0.10);
}
.cursor { background: #4f46e5; border-radius: 2px; }
.selection { background: rgba(79, 70, 229, 0.20); }

.syntax-keyword   { color: #7c3aed; }
.syntax-string    { color: #15803d; }
.syntax-comment   { color: #64748b; }
.syntax-number    { color: #c2410c; }
.syntax-function  { color: #2563eb; }
.syntax-type      { color: #b45309; }
.syntax-operator  { color: #0f766e; }
.syntax-tag       { color: #dc2626; }
.syntax-attribute { color: #9333ea; }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_css_parser_variables_gradients_and_keyframes() {
        let css = r#"
        :root {
            --accent: #ff2a85;
            --radius-lg: 14px;
        }
        @keyframes neon-loop {
            0%   { border-color: #9d4edd; }
            50%  { border-color: #ff2a85; }
            100% { border-color: #9d4edd; }
        }
        .menu {
            background: linear-gradient(135deg, #1a0f26, #2d1442);
            border-radius: var(--radius-lg);
            border: 2px solid var(--accent);
            box-shadow: 0 12px 28px rgba(255, 42, 133, 0.45);
            transition: 180ms;
            animation: neon-loop 5s linear infinite;
        }
        .syntax-keyword { color: #ff5ca8; }
        "#;

        let theme = CssTheme::parse(css, CssPreset::CustomCss);
        assert!((theme.menu.radius - 14.0).abs() < 0.01);
        assert!((theme.menu.border_width - 2.0).abs() < 0.01);
        assert!(theme.menu.bg2.is_some());
        assert!((theme.menu.shadow_blur - 28.0).abs() < 0.01);
        assert!((theme.menu_transition_secs - 0.18).abs() < 0.01);
        assert_eq!(theme.menu.anim, AnimKind::Keyframes(0));
        assert_eq!(theme.syntax_color("keyword"), Some([255, 92, 168]));
        assert!(theme.has_continuous_animation());
    }
}
