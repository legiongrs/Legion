use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const TITLE_ID: &str = "7952987A";
pub const LAUNCHER_VERSION: &str = "0.7.0";
pub const UPSTREAM_BASE: &str = "VODKA v0.9.1";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct LauncherConfig {
    pub ui_lang: String,
    pub game_dir: String,
    pub console: String,
    pub skip_intro: bool,

    // Display & Graphics (synced to env + settings.ini)
    pub resolution: String,
    pub display_mode: String,
    pub game_language: String,
    pub upscaler: String,
    pub upscaler_mode: String,
    pub dlss_preset: String,
    pub upscaler_sharpening: String,
    pub frame_generation: String,
    pub frame_generator: String,
    pub ray_tracing: String,
    pub ray_reconstruction: bool,
    pub raw_reflections: bool,
    pub reflex: String,
    pub texture_detail: String,
    pub texture_sharpness: String,
    pub anisotropic_filtering: bool,
    pub full_reflections: bool,
    pub color_filter: String,
    pub rain_fix: bool,
    pub depth_of_field: bool,
    pub gi_quality: String,
    pub gpu_detail_tier: String,
    pub motion_blur: String,
    pub first_person: String,

    // HUD Theme
    pub overlay_theme: String,

    // VODKA v0.9.1 + Legion v0.3..v0.6 exclusive flags
    pub stream_speed_rule: String,
    pub dstorage_fifo: bool,
    pub script_guard: bool,
    pub mouse_raw_batch: bool,
    pub legion_low_ram_mb: String,
    pub legion_tex_speed_demote: String,
    pub legion_priority: String,
    pub legion_async_saves: bool,
    pub legion_hires_sleep: bool,
    pub legion_card_heap_ahead: bool,
    pub legion_empty_list_fast: bool,
    pub legion_frame_breakdown: bool,
    pub legion_xell_sleep_off: bool,
    pub legion_xefg_hysteresis: bool,
    pub legion_d16_bias: bool,
    pub legion_raw_hash_cache: bool,
    pub legion_owned_tls_cache: bool,
    pub legion_shadow_mru: bool,
    pub legion_quiet_verdict: bool,
    pub hitch_threshold_ms: String,
    pub large_pages: bool,

    // Core runtime knobs
    pub kept_mips_mb: String,
    pub adaptive_mip_limits: bool,
    pub defer_lists: bool,
    pub thin_stream_yield: bool,
    pub frame_pacing: bool,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            ui_lang: "en".into(),
            game_dir: String::new(),
            console: "series-s".into(),
            skip_intro: true,

            resolution: "1920x1080".into(),
            display_mode: "borderless".into(),
            game_language: "en-US".into(),
            upscaler: "dlss".into(),
            upscaler_mode: "quality".into(),
            dlss_preset: "auto".into(),
            upscaler_sharpening: "0.2".into(),
            frame_generation: "2x".into(),
            frame_generator: "xess".into(),
            ray_tracing: "hardware".into(),
            ray_reconstruction: false,
            raw_reflections: false,
            reflex: "boost".into(),
            texture_detail: "full".into(),
            texture_sharpness: "sharp".into(),
            anisotropic_filtering: true,
            full_reflections: true,
            color_filter: "0%".into(),
            rain_fix: true,
            depth_of_field: true,
            gi_quality: "default".into(),
            gpu_detail_tier: "default".into(),
            motion_blur: "off".into(),
            first_person: "off".into(),

            overlay_theme: "legion".into(),

            stream_speed_rule: "soft".into(),
            dstorage_fifo: true,
            script_guard: true,
            mouse_raw_batch: false,
            legion_low_ram_mb: "1024".into(),
            legion_tex_speed_demote: "on".into(),
            legion_priority: "above_normal".into(),
            legion_async_saves: true,
            legion_hires_sleep: true,
            legion_card_heap_ahead: true,
            legion_empty_list_fast: true,
            legion_frame_breakdown: true,
            legion_xell_sleep_off: true,
            legion_xefg_hysteresis: true,
            legion_d16_bias: true,
            legion_raw_hash_cache: true,
            legion_owned_tls_cache: true,
            legion_shadow_mru: true,
            legion_quiet_verdict: true,
            hitch_threshold_ms: "120".into(),
            large_pages: false,

            kept_mips_mb: "1024".into(),
            adaptive_mip_limits: true,
            defer_lists: true,
            thin_stream_yield: true,
            frame_pacing: true,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Readiness {
    pub base_dir: String,
    pub exe_found: bool,
    pub exe_label: String,
    pub game_dir_valid: bool,
    pub runtimes_d3d12: bool,
    pub runtimes_dlss: bool,
    pub runtimes_fsr: bool,
    pub runtimes_xess: bool,
    pub runtimes_streamline: bool,
    pub has_get_runtimes: bool,
    pub shaders_count: usize,
    pub has_mfg_unlocker: bool,
    pub ram_total_gb: f64,
    pub ram_free_gb: f64,
    pub cpu_threads: usize,
    pub large_pages_granted: bool,
    pub running: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct LogSummary {
    pub exists: bool,
    pub size_kb: u64,
    pub build_line: String,
    pub samples: usize,
    pub fps_med: f64,
    pub fps_avg: f64,
    pub fps_max: f64,
    pub prep_med: f64,
    pub vram_max_mb: u64,
    pub xefg_med: f64,
    pub errors: usize,
    pub tail: Vec<String>,
}

impl LauncherConfig {
    pub fn load_from(base_dir: &Path) -> Self {
        let json_path = base_dir.join("legion-launcher.json");
        let mut cfg = fs::read_to_string(&json_path)
            .ok()
            .and_then(|s| serde_json::from_str::<LauncherConfig>(&s).ok())
            .unwrap_or_else(|| {
                let mut d = LauncherConfig::default();
                d.ui_lang = detect_os_ui_lang();
                d
            });

        // Fallback: read game-dir.txt if game_dir is empty
        if cfg.game_dir.trim().is_empty() {
            if let Ok(raw) = fs::read_to_string(base_dir.join("game-dir.txt")) {
                if let Some(line) = raw
                    .lines()
                    .map(str::trim)
                    .find(|l| !l.is_empty() && !l.starts_with('#'))
                {
                    cfg.game_dir = line.trim_matches('"').to_string();
                }
            }
        }
        // Fallback: check parent folder if user placed Legion inside the game directory
        if cfg.game_dir.trim().is_empty() {
            if let Some(parent) = base_dir.parent() {
                if parent.join("game_scarlett_master.exe").is_file() {
                    cfg.game_dir = parent.to_string_lossy().into_owned();
                }
            }
        }

        // Sync live [picture] fields from existing settings.ini if present
        let ini_path = base_dir.join("data").join(TITLE_ID).join("settings.ini");
        if let Ok(ini) = fs::read_to_string(&ini_path) {
            cfg.absorb_settings_ini(&ini);
        }

        cfg
    }

    pub fn absorb_settings_ini(&mut self, ini: &str) {
        let mut section = "";
        let mut saw_gpu_high = false;
        let mut saw_gpu_ultra = false;
        for line in ini.lines() {
            let clean = line.split(';').next().unwrap_or("").trim();
            if clean.is_empty() {
                continue;
            }
            if clean.starts_with('[') && clean.ends_with(']') {
                section = if clean.eq_ignore_ascii_case("[picture]") {
                    "picture"
                } else if clean.eq_ignore_ascii_case("[untested]") {
                    "untested"
                } else {
                    ""
                };
                continue;
            }
            if let Some((k, v)) = clean.split_once('=') {
                let key = k.trim().to_ascii_lowercase();
                let val = v.trim().to_ascii_lowercase();
                match section {
                    "picture" => match key.as_str() {
                        "upscaler" => self.upscaler = val,
                        "upscaler_mode" => self.upscaler_mode = val,
                        "upscaler_sharpening" => self.upscaler_sharpening = val,
                        "frame_generation" => self.frame_generation = val,
                        "frame_generator" => self.frame_generator = val,
                        "ray_reconstruction" => self.ray_reconstruction = matches!(val.as_str(), "on" | "1" | "true"),
                        "raw_reflections" => self.raw_reflections = matches!(val.as_str(), "on" | "1" | "true"),
                        "reflex" => self.reflex = val,
                        "texture_detail" => {
                            self.texture_detail = if val == "default" { "full".into() } else { val };
                        }
                        "texture_sharpness" => self.texture_sharpness = val,
                        "anisotropic_filtering" => self.anisotropic_filtering = !matches!(val.as_str(), "off" | "0" | "false"),
                        "full_reflections" => self.full_reflections = matches!(val.as_str(), "on" | "1" | "true"),
                        "color_filter" => self.color_filter = val,
                        "rain_fix" => self.rain_fix = !matches!(val.as_str(), "off" | "0" | "false"),
                        "depth_of_field" => self.depth_of_field = !matches!(val.as_str(), "off" | "0" | "false"),
                        "motion_blur" => self.motion_blur = val,
                        "first_person" => self.first_person = val,
                        _ => {}
                    },
                    "untested" => match key.as_str() {
                        "global_illumination_quality" if matches!(val.as_str(), "high" | "ultra" | "default") => {
                            self.gi_quality = val;
                        }
                        "directional_shadow_quality" | "pom_quality" | "water_quality" => {
                            if val == "ultra" {
                                saw_gpu_ultra = true;
                            } else if val == "high" {
                                saw_gpu_high = true;
                            }
                        }
                        _ => {}
                    },
                    _ => {}
                }
            }
        }
        if saw_gpu_ultra {
            self.gpu_detail_tier = "ultra".into();
        } else if saw_gpu_high {
            self.gpu_detail_tier = "high".into();
        }
    }

    pub fn save_to(&self, base_dir: &Path) -> Result<(), String> {
        let json_path = base_dir.join("legion-launcher.json");
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&json_path, text).map_err(|e| format!("Failed writing legion-launcher.json: {e}"))?;

        if !self.game_dir.trim().is_empty() {
            let _ = fs::write(base_dir.join("game-dir.txt"), format!("{}\r\n", self.game_dir.trim()));
        }

        // Safely update [picture] section in data/7952987A/settings.ini preserving all [untested] keys and comments
        let data_dir = base_dir.join("data").join(TITLE_ID);
        let _ = fs::create_dir_all(&data_dir);
        let ini_path = data_dir.join("settings.ini");
        let existing = fs::read_to_string(&ini_path).unwrap_or_default();
        let merged = merge_picture_settings(&existing, self);
        fs::write(&ini_path, merged).map_err(|e| format!("Failed writing settings.ini: {e}"))?;
        Ok(())
    }

    pub fn build_env(&self, base_dir: &Path) -> Vec<(String, String)> {
        let mut env = Vec::new();
        let push = |v: &mut Vec<(String, String)>, k: &str, val: String| {
            if !val.is_empty() {
                v.push((k.to_string(), val));
            }
        };

        push(&mut env, "LARP_GAME_DIR", self.game_dir.trim().to_string());
        push(&mut env, "LARP_CACHE_DIR", base_dir.join("cache").to_string_lossy().into_owned());
        push(&mut env, "LARP_DATA_DIR", base_dir.join("data").to_string_lossy().into_owned());
        push(
            &mut env,
            "LARP_SHADER_REPLACE",
            base_dir.join("shader-replace").to_string_lossy().into_owned(),
        );
        for (sub, var) in [
            ("dlss", "LARP_DLSS_PATH"),
            ("fsr", "LARP_FSR_PATH"),
            ("xess", "LARP_XESS_PATH"),
            ("streamline", "LARP_STREAMLINE_DIR"),
        ] {
            let p = base_dir.join(sub);
            if p.is_dir() {
                push(&mut env, var, p.to_string_lossy().into_owned());
            }
        }

        if self.resolution != "auto" && !self.resolution.trim().is_empty() {
            push(&mut env, "LARP_RESOLUTION", self.resolution.clone());
        }
        push(&mut env, "LARP_DISPLAY_MODE", self.display_mode.clone());
        if self.dlss_preset != "auto" && !self.dlss_preset.trim().is_empty() {
            push(&mut env, "LARP_DLSS_PRESET", self.dlss_preset.to_ascii_uppercase());
        }
        push(&mut env, "LARP_RT", self.ray_tracing.clone());
        push(&mut env, "LARP_GAME_LANGUAGE", self.game_language.clone());
        push(&mut env, "LARP_OVERLAY_THEME", self.overlay_theme.clone());
        push(&mut env, "LARP_LOG", "info".into());
        push(&mut env, "NO_COLOR", "1".into());

        // Core runtime knobs
        if self.kept_mips_mb != "auto" && !self.kept_mips_mb.trim().is_empty() {
            push(&mut env, "LARP_KEPT_MIPS_MB", self.kept_mips_mb.clone());
        }
        push(&mut env, "LARP_ADAPTIVE_MIP_LIMITS", if self.adaptive_mip_limits { "1" } else { "0" }.into());
        push(&mut env, "LARP_ARENA_KEEP", "0".into());
        push(&mut env, "LARP_DEFER_LISTS", if self.defer_lists { "1" } else { "0" }.into());
        push(&mut env, "LARP_THIN_STREAM_YIELD", if self.thin_stream_yield { "1" } else { "0" }.into());
        push(&mut env, "LARP_FRAME_PACING", if self.frame_pacing { "1" } else { "0" }.into());

        // Frame Generation env wiring
        let fg_mult = self.frame_generation.trim_end_matches(['x', 'X']);
        if self.frame_generator == "xess" && matches!(fg_mult, "2" | "3" | "4") {
            push(&mut env, "LARP_XESS_FG", fg_mult.into());
        } else if self.frame_generator == "dlss" && matches!(fg_mult, "2" | "3" | "4") {
            let mfg = base_dir.join("mfg").join("MFGUnlocker.dll");
            if mfg.is_file() {
                push(&mut env, "LARP_MFG_UNLOCKER", mfg.to_string_lossy().into_owned());
            }
        }

        // VODKA v0.9.1 streaming, stability & input knobs
        if matches!(self.stream_speed_rule.as_str(), "soft" | "off") {
            push(&mut env, "LARP_STREAM_SPEED_RULE", self.stream_speed_rule.clone());
        } else if self.legion_tex_speed_demote == "off" {
            push(&mut env, "LEGION_TEX_SPEED_DEMOTE", "off".into());
        }
        push(&mut env, "LARP_DSTORAGE_BARRIER_PRIO", if self.dstorage_fifo { "1" } else { "0" }.into());
        push(&mut env, "LARP_DSTORAGE_SHIELD", if self.dstorage_fifo { "1" } else { "0" }.into());
        push(&mut env, "LARP_SCRIPT_GUARD", if self.script_guard { "1" } else { "0" }.into());
        if self.mouse_raw_batch {
            push(&mut env, "LARP_MOUSE_RAW_BATCH", "1".into());
        }

        // Legion exclusive flags
        if self.legion_low_ram_mb != "off" && !self.legion_low_ram_mb.trim().is_empty() {
            push(&mut env, "LEGION_LOW_RAM_MB", self.legion_low_ram_mb.clone());
        }
        if self.legion_priority != "normal" && !self.legion_priority.trim().is_empty() {
            push(&mut env, "LEGION_PRIORITY", self.legion_priority.clone());
        }
        push(&mut env, "LEGION_ASYNC_SAVES", if self.legion_async_saves { "on" } else { "off" }.into());
        push(&mut env, "LEGION_HIRES_SLEEP", if self.legion_hires_sleep { "on" } else { "off" }.into());
        push(&mut env, "LEGION_CARD_HEAP_AHEAD", if self.legion_card_heap_ahead { "on" } else { "off" }.into());
        push(&mut env, "LEGION_EMPTY_LIST_FAST", if self.legion_empty_list_fast { "on" } else { "off" }.into());
        push(&mut env, "LEGION_FRAME_BREAKDOWN", if self.legion_frame_breakdown { "on" } else { "off" }.into());
        push(&mut env, "LEGION_XELL_SLEEP", if self.legion_xell_sleep_off { "off" } else { "on" }.into());
        push(&mut env, "LEGION_XEFG_HYSTERESIS", if self.legion_xefg_hysteresis { "on" } else { "off" }.into());
        push(&mut env, "LEGION_D16_BIAS", if self.legion_d16_bias { "on" } else { "off" }.into());
        push(&mut env, "LEGION_RAW_HASH_CACHE", if self.legion_raw_hash_cache { "on" } else { "off" }.into());
        push(&mut env, "LEGION_OWNED_TLS_CACHE", if self.legion_owned_tls_cache { "on" } else { "off" }.into());
        push(&mut env, "LEGION_SHADOW_MRU", if self.legion_shadow_mru { "on" } else { "off" }.into());
        push(&mut env, "LEGION_QUIET_VERDICT", if self.legion_quiet_verdict { "on" } else { "off" }.into());
        if !self.hitch_threshold_ms.trim().is_empty() && self.hitch_threshold_ms != "default" {
            push(&mut env, "LARP_HITCH_MS", self.hitch_threshold_ms.trim().to_string());
        }
        if self.large_pages {
            push(&mut env, "MIMALLOC_ALLOW_LARGE_OS_PAGES", "1".into());
        }

        env
    }
}

/// GPU-only `[untested]` keys managed by Legion visual presets.
/// Strictly excludes CPU draw-call knobs (`lod_scale`, `grass_lod`, `small_cull_threshold`)
/// and `rt_local_shadows` (which scales BVH instance lists 1 -> 33 on Series S).
const MANAGED_GPU_UNTESTED_KEYS: &[&str] = &[
    "global_illumination_quality",
    "directional_shadow_quality",
    "shadow_soft_shadows",
    "water_quality",
    "water_lighting_quality",
    "water_reflection_res_x",
    "water_reflection_res_y",
    "water_reflection_ssr",
    "volumetrics_quality",
    "volumetrics_lighting_quality",
    "pom_quality",
    "tessellation",
    "subsurface_scatter_quality",
    "alpha_transmission",
    "mirror_quality",
];

fn gpu_untested_updates(cfg: &LauncherConfig) -> BTreeMap<&'static str, String> {
    let mut m = BTreeMap::new();
    match cfg.gpu_detail_tier.as_str() {
        "high" => {
            m.insert("directional_shadow_quality", "high".into());
            m.insert("shadow_soft_shadows", "high".into());
            m.insert("water_quality", "high".into());
            m.insert("water_reflection_ssr", "on".into());
            m.insert("volumetrics_quality", "high".into());
            m.insert("pom_quality", "high".into());
            m.insert("subsurface_scatter_quality", "high".into());
            m.insert("alpha_transmission", "high".into());
            m.insert("mirror_quality", "high".into());
        }
        "ultra" => {
            m.insert("directional_shadow_quality", "ultra".into());
            m.insert("shadow_soft_shadows", "ultra".into());
            m.insert("water_quality", "ultra".into());
            m.insert("water_lighting_quality", "ultra".into());
            m.insert("water_reflection_res_x", "1024".into());
            m.insert("water_reflection_res_y", "512".into());
            m.insert("water_reflection_ssr", "on".into());
            m.insert("volumetrics_quality", "ultra".into());
            m.insert("volumetrics_lighting_quality", "high".into());
            m.insert("pom_quality", "ultra".into());
            m.insert("tessellation", "high".into());
            m.insert("subsurface_scatter_quality", "ultra".into());
            m.insert("alpha_transmission", "ultra".into());
            m.insert("mirror_quality", "ultra".into());
        }
        _ => {}
    }
    if matches!(cfg.gi_quality.as_str(), "high" | "ultra") {
        m.insert("global_illumination_quality", cfg.gi_quality.clone());
    }
    m
}

/// Updates only the `[picture]` keys and managed GPU-only `[untested]` keys
/// while keeping every comment and every user/CPU `[untested]` key intact.
pub fn merge_picture_settings(existing: &str, cfg: &LauncherConfig) -> String {
    let mut updates: BTreeMap<&'static str, String> = BTreeMap::new();
    let rr_on = cfg.ray_reconstruction || cfg.raw_reflections;
    let upscaler = if cfg.raw_reflections { "dlss".to_string() } else { cfg.upscaler.clone() };
    let tex_detail = if cfg.texture_detail == "default" {
        "full".to_string()
    } else {
        cfg.texture_detail.clone()
    };
    updates.insert("frame_rate", "60".into());
    updates.insert("upscaler", upscaler);
    updates.insert("upscaler_mode", cfg.upscaler_mode.clone());
    updates.insert("upscaler_sharpening", cfg.upscaler_sharpening.clone());
    updates.insert("ray_reconstruction", if rr_on { "on" } else { "off" }.into());
    updates.insert("raw_reflections", if cfg.raw_reflections { "on" } else { "off" }.into());
    updates.insert("frame_generation", cfg.frame_generation.clone());
    updates.insert("frame_generator", cfg.frame_generator.clone());
    updates.insert("reflex", cfg.reflex.clone());
    updates.insert("texture_detail", tex_detail);
    updates.insert("texture_sharpness", cfg.texture_sharpness.clone());
    updates.insert("anisotropic_filtering", if cfg.anisotropic_filtering { "on" } else { "off" }.into());
    updates.insert("full_reflections", if cfg.full_reflections { "on" } else { "off" }.into());
    updates.insert("color_filter", cfg.color_filter.clone());
    updates.insert("rain_fix", if cfg.rain_fix { "on" } else { "off" }.into());
    updates.insert("depth_of_field", if cfg.depth_of_field { "on" } else { "off" }.into());
    updates.insert("motion_blur", cfg.motion_blur.clone());
    updates.insert("first_person", cfg.first_person.clone());

    let gpu_updates = gpu_untested_updates(cfg);

    if existing.trim().is_empty() {
        let mut out = format!(
            "; Managed by Legion Launcher v{LAUNCHER_VERSION} (base {UPSTREAM_BASE})\r\n\r\n[picture]\r\n"
        );
        for (k, v) in &updates {
            out.push_str(&format!("{k} = {v}\r\n"));
        }
        if !gpu_updates.is_empty() {
            out.push_str("\r\n[untested]\r\n");
            for (k, v) in &gpu_updates {
                out.push_str(&format!("{k} = {v}\r\n"));
            }
        }
        return out;
    }

    let mut out = Vec::new();
    let mut section = "";
    let mut saw_picture = false;
    let mut saw_untested = false;
    let mut written_pic: Vec<&'static str> = Vec::new();
    let mut written_gpu: Vec<&'static str> = Vec::new();

    for raw_line in existing.lines() {
        let clean = raw_line.split(';').next().unwrap_or("").trim();
        if clean.starts_with('[') && clean.ends_with(']') {
            if section == "picture" {
                for (k, v) in &updates {
                    if !written_pic.contains(k) {
                        out.push(format!("{k} = {v}"));
                        written_pic.push(k);
                    }
                }
            } else if section == "untested" {
                for (k, v) in &gpu_updates {
                    if !written_gpu.contains(k) {
                        out.push(format!("{k} = {v}"));
                        written_gpu.push(k);
                    }
                }
            }
            if clean.eq_ignore_ascii_case("[picture]") {
                section = "picture";
                saw_picture = true;
            } else if clean.eq_ignore_ascii_case("[untested]") {
                section = "untested";
                saw_untested = true;
            } else {
                section = "";
            }
            out.push(raw_line.to_string());
            continue;
        }
        if section == "picture" {
            if let Some((k, _)) = clean.split_once('=') {
                let key_l = k.trim().to_ascii_lowercase();
                if let Some((&canon, new_val)) = updates.iter().find(|(uk, _)| **uk == key_l) {
                    out.push(format!("{canon} = {new_val}"));
                    written_pic.push(canon);
                    continue;
                }
            }
        } else if section == "untested" {
            if let Some((k, _)) = clean.split_once('=') {
                let key_l = k.trim().to_ascii_lowercase();
                if MANAGED_GPU_UNTESTED_KEYS.iter().any(|&mk| mk == key_l) {
                    if let Some((&canon, new_val)) = gpu_updates.iter().find(|(uk, _)| **uk == key_l) {
                        out.push(format!("{canon} = {new_val}"));
                        written_gpu.push(canon);
                    }
                    // Otherwise omit managed key when user switched back to Console Default.
                    continue;
                }
            }
        }
        out.push(raw_line.to_string());
    }

    if section == "picture" {
        for (k, v) in &updates {
            if !written_pic.contains(k) {
                out.push(format!("{k} = {v}"));
                written_pic.push(k);
            }
        }
    } else if section == "untested" {
        for (k, v) in &gpu_updates {
            if !written_gpu.contains(k) {
                out.push(format!("{k} = {v}"));
                written_gpu.push(k);
            }
        }
    }

    if !saw_picture {
        let mut prefix = vec!["[picture]".to_string()];
        for (k, v) in &updates {
            prefix.push(format!("{k} = {v}"));
        }
        prefix.push(String::new());
        prefix.extend(out);
        out = prefix;
    }
    if !saw_untested && !gpu_updates.is_empty() {
        out.push(String::new());
        out.push("[untested]".to_string());
        for (k, v) in &gpu_updates {
            out.push(format!("{k} = {v}"));
        }
    }

    let mut res = out.join("\r\n");
    res.push_str("\r\n");
    res
}

pub fn parse_log_summary(log_path: &Path) -> LogSummary {
    let Ok(meta) = fs::metadata(log_path) else {
        return LogSummary {
            exists: false,
            size_kb: 0,
            build_line: String::new(),
            samples: 0,
            fps_med: 0.0,
            fps_avg: 0.0,
            fps_max: 0.0,
            prep_med: 0.0,
            vram_max_mb: 0,
            xefg_med: 0.0,
            errors: 0,
            tail: Vec::new(),
        };
    };

    let text = fs::read_to_string(log_path).unwrap_or_default();
    let mut build_line = String::new();
    let mut fps_vals: Vec<f64> = Vec::new();
    let mut prep_vals: Vec<f64> = Vec::new();
    let mut xefg_vals: Vec<f64> = Vec::new();
    let mut vram_max_mb: u64 = 0;
    let mut errors: usize = 0;
    let mut all_lines: Vec<&str> = Vec::new();

    for line in text.lines() {
        all_lines.push(line);
        if build_line.is_empty() && line.contains("legion build") {
            build_line = line.to_string();
        }
        if line.contains(" ERROR ") || line.contains("panic") || line.contains("0x887A0005") {
            errors += 1;
        }
        if line.contains("draws/frame") && line.contains("(0 being made)") {
            if let Some((fps, prep, draws)) = parse_fps_line(line) {
                if draws >= 500 {
                    fps_vals.push(fps);
                    prep_vals.push(prep);
                }
            }
        }
        if line.contains("XeSS frame generation:") && line.contains("0 without inputs") {
            if let Some(shown) = parse_xefg_shown(line) {
                xefg_vals.push(shown);
            }
        }
        if line.contains("card_mb=") {
            if let Some(mb) = extract_u64_after(line, "card_mb=") {
                vram_max_mb = vram_max_mb.max(mb);
            }
        }
    }

    let median = |v: &mut Vec<f64>| -> f64 {
        if v.is_empty() {
            return 0.0;
        }
        v.sort_by(|a, b| a.total_cmp(b));
        v[v.len() / 2]
    };

    let samples = fps_vals.len();
    let fps_avg = if samples > 0 {
        fps_vals.iter().sum::<f64>() / samples as f64
    } else {
        0.0
    };
    let fps_max = fps_vals.iter().copied().fold(0.0_f64, f64::max);
    let fps_med = median(&mut fps_vals);
    let prep_med = median(&mut prep_vals);
    let xefg_med = median(&mut xefg_vals);

    let start = all_lines.len().saturating_sub(45);
    let tail = all_lines[start..].iter().map(|s| (*s).to_string()).collect();

    LogSummary {
        exists: true,
        size_kb: meta.len() / 1024,
        build_line,
        samples,
        fps_med,
        fps_avg,
        fps_max,
        prep_med,
        vram_max_mb,
        xefg_med,
        errors,
        tail,
    }
}

fn parse_fps_line(line: &str) -> Option<(f64, f64, u64)> {
    let fps_idx = line.find(" fps, ")?;
    let fps_str = line[..fps_idx].split_whitespace().last()?;
    let fps: f64 = fps_str.parse().ok()?;

    let prep_idx = line.find(" ms preparing:")?;
    let prep_str = line[..prep_idx].split('(').last()?.trim();
    let prep: f64 = prep_str.parse().ok()?;

    let draws_idx = line.find(" draws/frame")?;
    let draws_str = line[..draws_idx].split_whitespace().last()?;
    let draws: u64 = draws_str.parse().ok()?;

    Some((fps, prep, draws))
}

fn parse_xefg_shown(line: &str) -> Option<f64> {
    let idx = line.find(" pictures shown")?;
    let num = line[..idx].split_whitespace().last()?;
    num.parse().ok()
}

fn extract_u64_after(line: &str, needle: &str) -> Option<u64> {
    let idx = line.find(needle)? + needle.len();
    let digits: String = line[idx..].chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

pub fn detect_exe_label(exe_path: &Path) -> String {
    let Ok(bytes) = fs::read(exe_path) else {
        return "Not found".into();
    };
    let needle = b"LEGION-BUILD-ID:";
    if let Some(pos) = bytes.windows(needle.len()).position(|w| w == needle) {
        let rest = &bytes[pos + needle.len()..];
        let end = rest.iter().position(|&b| b == b';').unwrap_or(rest.len().min(64));
        let id = String::from_utf8_lossy(&rest[..end]);
        let cpu = if bytes.windows(18).any(|w| w == b"VODKA-CPU:x86-64-v3") {
            "x86-64-v3"
        } else {
            "native"
        };
        let short_commit: String = id.split('-').next().unwrap_or("").chars().take(7).collect();
        let mode = if id.contains("pgo-use") {
            "PGO"
        } else if id.contains("pgo-gen") {
            "PGO-Gen"
        } else if id.contains("fast") {
            "Fast"
        } else {
            "Release"
        };
        return if short_commit.is_empty() {
            format!("v{LAUNCHER_VERSION} · {cpu} {mode}")
        } else {
            format!("v{LAUNCHER_VERSION} · {cpu} {mode} ({short_commit})")
        };
    }
    format!("v{LAUNCHER_VERSION} · base {UPSTREAM_BASE}")
}

#[cfg(windows)]
fn detect_os_ui_lang() -> String {
    use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
    let lang_id = unsafe { GetUserDefaultUILanguage() };
    // Primary language ID 0x16 = LANG_PORTUGUESE
    if (lang_id & 0x03FF) == 0x16 {
        "pt".into()
    } else {
        "en".into()
    }
}

#[cfg(not(windows))]
fn detect_os_ui_lang() -> String {
    "en".into()
}

pub fn base_dir_from_exe() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_picture_preserves_untested_and_comments() {
        let orig = "; Header comment\r\n[picture]\r\nupscaler = dlss\r\nupscaler_mode = balanced\r\n\r\n[untested]\r\nlod_scale = 0.5\r\ngrass_lod = 0.5\r\nsmall_cull_threshold = 2\r\n";
        let mut cfg = LauncherConfig::default();
        cfg.upscaler_mode = "quality".into();
        cfg.frame_generation = "2x".into();
        cfg.gi_quality = "ultra".into();
        cfg.gpu_detail_tier = "high".into();
        cfg.color_filter = "25%".into();
        let merged = merge_picture_settings(orig, &cfg);
        assert!(merged.contains("; Header comment"));
        assert!(merged.contains("upscaler_mode = quality"));
        assert!(merged.contains("frame_generation = 2x"));
        assert!(merged.contains("texture_detail = full"));
        assert!(merged.contains("anisotropic_filtering = on"));
        assert!(merged.contains("full_reflections = on"));
        assert!(merged.contains("color_filter = 25%"));
        assert!(merged.contains("[untested]"));
        assert!(merged.contains("lod_scale = 0.5"));
        assert!(merged.contains("grass_lod = 0.5"));
        assert!(merged.contains("small_cull_threshold = 2"));
        assert!(merged.contains("global_illumination_quality = ultra"));
        assert!(merged.contains("directional_shadow_quality = high"));
        assert!(merged.contains("pom_quality = high"));
        assert!(!merged.contains("rt_local_shadows"), "must never mutate CPU-heavy rt_local_shadows");

        // Switching back to console default removes managed GPU keys while preserving CPU cuts.
        cfg.gi_quality = "default".into();
        cfg.gpu_detail_tier = "default".into();
        let reverted = merge_picture_settings(&merged, &cfg);
        assert!(reverted.contains("lod_scale = 0.5"));
        assert!(reverted.contains("grass_lod = 0.5"));
        assert!(reverted.contains("small_cull_threshold = 2"));
        assert!(!reverted.contains("global_illumination_quality"));
        assert!(!reverted.contains("directional_shadow_quality"));
    }

    #[test]
    fn parse_fps_and_xefg_lines_accurately() {
        let l = "2026-12-23T05:00:00Z  INFO larp_gpu::host: 20.8 fps, 48.1 ms/frame (7.9 ms preparing: copies 0.4 ms 0.8 MB; 0.0 ms on the GPU; 0.1 ms copying back 0.0 MB), 4920 draws/frame; dropped per frame: 0 without a host pipeline (0 being made)";
        assert_eq!(parse_fps_line(l), Some((20.8, 7.9, 4920)));
        let x = "XeSS frame generation: 20.5 presents a second, 41.0 pictures shown; between presents longest 66.6 ms; 0 without inputs";
        assert_eq!(parse_xefg_shown(x), Some(41.0));
    }

    #[test]
    fn env_builder_emits_all_legion_flags() {
        let cfg = LauncherConfig::default();
        let env = cfg.build_env(Path::new(r"D:\Games\Legion"));
        let has = |k: &str, v: &str| env.iter().any(|(ek, ev)| ek == k && ev == v);
        assert!(has("LEGION_XELL_SLEEP", "off"));
        assert!(has("LEGION_XEFG_HYSTERESIS", "on"));
        assert!(has("LEGION_D16_BIAS", "on"));
        assert!(has("LEGION_RAW_HASH_CACHE", "on"));
        assert!(has("LEGION_OWNED_TLS_CACHE", "on"));
        assert!(has("LEGION_SHADOW_MRU", "on"));
        assert!(has("LEGION_QUIET_VERDICT", "on"));
        assert!(has("LARP_HITCH_MS", "120"));
        assert!(has("LEGION_ASYNC_SAVES", "on"));
        assert!(has("LEGION_HIRES_SLEEP", "on"));
        assert!(has("LEGION_CARD_HEAP_AHEAD", "on"));
        assert!(has("LEGION_EMPTY_LIST_FAST", "on"));
        assert!(has("LEGION_FRAME_BREAKDOWN", "on"));
        assert!(has("LEGION_LOW_RAM_MB", "1024"));
        assert!(has("LARP_STREAM_SPEED_RULE", "soft"));
        assert!(has("LARP_DSTORAGE_BARRIER_PRIO", "1"));
        assert!(has("LARP_DSTORAGE_SHIELD", "1"));
        assert!(has("LARP_SCRIPT_GUARD", "1"));
        assert!(has("LEGION_PRIORITY", "above_normal"));
        assert!(has("LARP_XESS_FG", "2"));
    }
}
