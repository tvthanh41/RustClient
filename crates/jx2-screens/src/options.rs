use std::path::PathBuf;

use jx2_app::config::{AppConfig, WindowMode, LEGACY_RESOLUTIONS, RESOLUTION_1024X768};
use jx2_app::user_settings::UiCommonConfig;
use jx2_audio::{AudioEngine, Bus, DEFAULT_RAMP};
use jx2_ui::layout::{RawValue, WndClass};
use jx2_ui::render::append_solid_box;
use jx2_ui::tree::WidgetFlags;
use jx2_ui::{parse_layout, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RectI, UiTextCmd};

use crate::login::bind_legacy_widget;
use crate::role_select::{has_legacy_sprite, prepend_panel_background};

pub const OPTIONS_SCREEN_HASH: u32 = 0x4A58_350A;
pub const LEGACY_SYSTEM_MENU_HASH: u32 = 0xb2b0_d28a;
pub const LEGACY_OPTIONS_HASH: u32 = 0xa6e7_7a63;

pub const fn is_system_menu_hash(hash: u32) -> bool {
    hash == crate::host::SYSTEM_MENU_HASH || hash == LEGACY_SYSTEM_MENU_HASH
}

pub const fn is_options_hash(hash: u32) -> bool {
    hash == OPTIONS_SCREEN_HASH || hash == LEGACY_OPTIONS_HASH
}

pub const SCRIPT_OPT_MODE_WINDOWED: &str = "OptModeWindowed()";
pub const SCRIPT_OPT_MODE_BORDERLESS: &str = "OptModeBorderless()";
pub const SCRIPT_OPT_VOL_DEC: &str = "OptVolDec()";
pub const SCRIPT_OPT_VOL_INC: &str = "OptVolInc()";
pub const SCRIPT_OPT_APPLY: &str = "OptApply()";
pub const SCRIPT_OPT_CANCEL: &str = "OptCancel()";
pub const SCRIPT_OPT_RES_NEXT: &str = "OptResNext()";
pub const SCRIPT_OPT_POP_MENU: &str = "OptPopMenu()";
pub const SCRIPT_OPT_DEFAULT: &str = "OptDefault()";
pub const SCRIPT_OPT_MUSIC_DEC: &str = "OptMusicDec()";
pub const SCRIPT_OPT_MUSIC_INC: &str = "OptMusicInc()";
pub const SCRIPT_OPT_SFX_DEC: &str = "OptSfxDec()";
pub const SCRIPT_OPT_SFX_INC: &str = "OptSfxInc()";
pub const SCRIPT_OPT_AMBIENT_DEC: &str = "OptAmbientDec()";
pub const SCRIPT_OPT_AMBIENT_INC: &str = "OptAmbientInc()";
pub const SCRIPT_OPT_TOGGLE_HIDE_NEAR: &str = "OptToggleHideNear()";
pub const SCRIPT_OPT_TOGGLE_EXCHANGE: &str = "OptToggleExchange()";
pub const SCRIPT_OPT_TOGGLE_LIGHT: &str = "OptToggleLight()";
pub const SCRIPT_OPT_TOGGLE_OUTFITS: &str = "OptToggleOutfits()";
pub const SCRIPT_OPT_TOGGLE_ENHANCE: &str = "OptToggleEnhance()";
pub const SCRIPT_OPT_TOGGLE_GAME_HELP: &str = "OptToggleGameHelp()";
pub const SCRIPT_OPT_HELP: &str = "Open([[help]])";
pub const SCRIPT_SYS_TRUSTEESHIP: &str = "Open([[trusteeship]])";

const OPTIONS_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=220\n\
Top=140\n\
Width=360\n\
Height=336\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=16\n\
Top=12\n\
Width=328\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=OPTIONS\n\
\n\
[ModeLabel]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=16\n\
Top=44\n\
Width=328\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=MODE: WINDOWED\n\
\n\
[WindowedBtn]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=16\n\
Top=70\n\
Width=140\n\
Height=28\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=WINDOWED\n\
Script=OptModeWindowed()\n\
\n\
[BorderlessBtn]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=172\n\
Top=70\n\
Width=140\n\
Height=28\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=BORDERLESS\n\
Script=OptModeBorderless()\n\
\n\
[VolLabel]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=16\n\
Top=114\n\
Width=200\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=VOLUME: 100\n\
\n\
[VolDownBtn]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=224\n\
Top=110\n\
Width=44\n\
Height=28\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=-10\n\
Script=OptVolDec()\n\
\n\
[VolUpBtn]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=276\n\
Top=110\n\
Width=44\n\
Height=28\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=+10\n\
Script=OptVolInc()\n\
\n\
[AmbientLabel]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=16\n\
Top=150\n\
Width=200\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=AMBIENT: 100\n\
\n\
[AmbientDownBtn]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=224\n\
Top=146\n\
Width=44\n\
Height=28\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=-10\n\
Script=OptAmbientDec()\n\
\n\
[AmbientUpBtn]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=276\n\
Top=146\n\
Width=44\n\
Height=28\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=+10\n\
Script=OptAmbientInc()\n\
\n\
[ResLabel]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=16\n\
Top=182\n\
Width=200\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=RES: 1024x768\n\
\n\
[ResNextBtn]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=224\n\
Top=178\n\
Width=96\n\
Height=28\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=NEXT RES\n\
Script=OptResNext()\n\
\n\
[ApplyBtn]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=16\n\
Top=230\n\
Width=140\n\
Height=32\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=APPLY\n\
Script=OptApply()\n\
\n\
[CancelBtn]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=172\n\
Top=230\n\
Width=140\n\
Height=32\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=CANCEL\n\
Script=OptCancel()\n\
\n\
[StatusText]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=16\n\
Top=276\n\
Width=328\n\
Height=24\n\
Font=12\n\
Color=255,255,255\n\
$Text=\n\
";

pub(crate) fn options_layout() -> LayoutDoc {
    parse_layout(OPTIONS_INI, OPTIONS_SCREEN_HASH)
}

/// Persistence and live-state boundary for [`OptionsScreen`].
pub trait SettingsSink {
    fn window_mode(&self) -> WindowMode;
    fn resolution(&self) -> (u32, u32);
    fn master_volume(&self) -> u8;
    fn music_volume(&self) -> u8 {
        self.master_volume()
    }
    fn sfx_volume(&self) -> u8 {
        self.master_volume()
    }
    fn ambient_volume(&self) -> u8 {
        self.master_volume()
    }
    fn apply_audio_buses(&mut self, _music_volume: u8, _sfx_volume: u8) {}
    fn apply_ambient_bus(&mut self, _ambient_volume: u8) {}
    fn apply_and_save(
        &mut self,
        mode: WindowMode,
        resolution: (u32, u32),
        master_volume: u8,
    ) -> Result<(), String>;
}

/// Single shared `AudioEngine` owned across `LiveSettingsSink` and `WorldAudioDirector`.
pub type SharedAudioEngine = std::rc::Rc<std::cell::RefCell<AudioEngine>>;

/// Live [`SettingsSink`] backed by `config.ini`, `AudioEngine`, and a display-settings (mode+resolution) callback.
pub struct LiveSettingsSink<F: FnMut(WindowMode, (u32, u32))> {
    config: AppConfig,
    config_path: PathBuf,
    audio: SharedAudioEngine,
    apply_window: F,
}

impl<F: FnMut(WindowMode, (u32, u32))> LiveSettingsSink<F> {
    pub fn new(
        config: AppConfig,
        config_path: PathBuf,
        audio: SharedAudioEngine,
        apply_window: F,
    ) -> Self {
        Self {
            config,
            config_path,
            audio,
            apply_window,
        }
    }
}

impl<F: FnMut(WindowMode, (u32, u32))> SettingsSink for LiveSettingsSink<F> {
    fn window_mode(&self) -> WindowMode {
        self.config.mode
    }

    fn resolution(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    fn master_volume(&self) -> u8 {
        self.audio.borrow().volume(Bus::Master)
    }

    fn music_volume(&self) -> u8 {
        self.audio.borrow().volume(Bus::Music)
    }

    fn sfx_volume(&self) -> u8 {
        self.audio.borrow().volume(Bus::Sfx)
    }

    fn ambient_volume(&self) -> u8 {
        self.audio.borrow().volume(Bus::Ambient)
    }

    fn apply_audio_buses(&mut self, music_volume: u8, sfx_volume: u8) {
        let mut audio = self.audio.borrow_mut();
        audio.set_volume(Bus::Music, music_volume.min(100));
        audio.set_volume(Bus::Sfx, sfx_volume.min(100));
        audio.update(DEFAULT_RAMP);
        let _ = audio.save_config();
    }

    fn apply_ambient_bus(&mut self, ambient_volume: u8) {
        let mut audio = self.audio.borrow_mut();
        audio.set_volume(Bus::Ambient, ambient_volume.min(100));
        audio.update(DEFAULT_RAMP);
        let _ = audio.save_config();
    }

    fn apply_and_save(
        &mut self,
        mode: WindowMode,
        resolution: (u32, u32),
        master_volume: u8,
    ) -> Result<(), String> {
        let prev_mode = self.config.mode;
        let prev_res = (self.config.width, self.config.height);
        let prev_vol = self.audio.borrow().volume(Bus::Master);
        let vol = master_volume.min(100);

        // Refresh from disk before mutating so unrelated INI sections (e.g. [login]) survive.
        if self.config_path.is_file() {
            self.config =
                AppConfig::from_file(&self.config_path).unwrap_or_else(|_| self.config.clone());
        }
        let mut prev_config = self.config.clone();
        prev_config.mode = prev_mode;
        prev_config.width = prev_res.0;
        prev_config.height = prev_res.1;

        (self.apply_window)(mode, resolution);
        self.config.mode = mode;
        self.config.width = resolution.0;
        self.config.height = resolution.1;
        {
            let mut audio = self.audio.borrow_mut();
            audio.set_volume(Bus::Master, vol);
            // Complete the 40ms mixer ramp without advancing past the 1s debounce flush.
            audio.update(DEFAULT_RAMP);
        }

        if let Err(e) = self.config.save_to_file(&self.config_path) {
            (self.apply_window)(prev_mode, prev_res);
            self.config = prev_config;
            let mut audio = self.audio.borrow_mut();
            audio.set_volume(Bus::Master, prev_vol);
            audio.update(DEFAULT_RAMP);
            return Err(format!("SAVE FAILED: {e}"));
        }

        let audio_save = self.audio.borrow_mut().save_config();
        if let Err(e) = audio_save {
            self.config = prev_config;
            let _ = self.config.save_to_file(&self.config_path);
            (self.apply_window)(prev_mode, prev_res);
            let mut audio = self.audio.borrow_mut();
            audio.set_volume(Bus::Master, prev_vol);
            audio.update(DEFAULT_RAMP);
            return Err(format!("SAVE FAILED: {e}"));
        }

        Ok(())
    }
}

/// Draft state and widget synchronization for the in-game Options overlay.
#[derive(Debug, Clone)]
pub struct OptionsScreen {
    draft_mode: WindowMode,
    draft_resolution: (u32, u32),
    resolutions: Vec<(u32, u32)>,
    resolution_dropdown_open: bool,
    draft_volume: u8,
    draft_music_volume: u8,
    draft_sfx_volume: u8,
    draft_ambient_volume: u8,
    pub hide_near_player: bool,
    pub allow_exchange: bool,
    pub light_switch: bool,
    pub show_outfits: bool,
    pub show_enhance: bool,
    pub game_help: bool,
    ui_common_ini_path: Option<PathBuf>,
    status: String,
}

impl Default for OptionsScreen {
    fn default() -> Self {
        Self {
            draft_mode: WindowMode::Windowed,
            draft_resolution: RESOLUTION_1024X768,
            resolutions: LEGACY_RESOLUTIONS.to_vec(),
            resolution_dropdown_open: false,
            draft_volume: 100,
            draft_music_volume: 100,
            draft_sfx_volume: 100,
            draft_ambient_volume: 100,
            hide_near_player: false,
            allow_exchange: true,
            light_switch: true,
            show_outfits: true,
            show_enhance: true,
            game_help: true,
            ui_common_ini_path: None,
            status: String::new(),
        }
    }
}

/// Live runtime checkbox state for `KUiOptions` (`0x006ffb90..0x00701600`).
/// See `docs/evidence/core-ui-stage2-integration-closure.md`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OptionsRuntimeToggles {
    pub hide_near_player: bool,
    pub allow_exchange: bool,
    pub light_switch: bool,
    pub show_outfits: bool,
    pub show_enhance: bool,
    pub game_help: bool,
}

impl OptionsScreen {
    /// Returns live runtime options (disk persistence is owned by `R-18B`).
    #[must_use]
    pub fn runtime_toggles(&self) -> OptionsRuntimeToggles {
        OptionsRuntimeToggles {
            hide_near_player: self.hide_near_player,
            allow_exchange: self.allow_exchange,
            light_switch: self.light_switch,
            show_outfits: self.show_outfits,
            show_enhance: self.show_enhance,
            game_help: self.game_help,
        }
    }
    pub fn open_from(&mut self, sink: Option<&dyn SettingsSink>) {
        match sink {
            Some(s) => {
                self.draft_mode = s.window_mode();
                self.draft_resolution = s.resolution();
                self.draft_volume = s.master_volume().min(100);
                self.draft_music_volume = s.music_volume().min(100);
                self.draft_sfx_volume = s.sfx_volume().min(100);
                self.draft_ambient_volume = s.ambient_volume().min(100);
            }
            None => {
                self.draft_mode = WindowMode::Windowed;
                self.draft_resolution = RESOLUTION_1024X768;
                self.draft_volume = 100;
                self.draft_music_volume = 100;
                self.draft_sfx_volume = 100;
                self.draft_ambient_volume = 100;
            }
        }
        self.load_toggles_from_ui_common();
        self.resolution_dropdown_open = false;
        self.status.clear();
    }

    fn load_toggles_from_ui_common(&mut self) {
        let Some(path) = self.ui_common_ini_path.as_deref() else {
            return;
        };
        if !path.is_file() {
            return;
        }
        if let Ok(cfg) = UiCommonConfig::load(path) {
            self.hide_near_player = cfg.option(0) != 0;
            self.allow_exchange = cfg.option(1) != 0;
            self.light_switch = cfg.option(2) != 0;
            self.show_outfits = cfg.option(3) != 0;
            self.show_enhance = cfg.option(4) != 0;
            self.game_help = cfg.option(5) != 0;
        }
    }

    pub fn set_ui_common_ini_path(&mut self, path: PathBuf) {
        self.ui_common_ini_path = Some(path);
        self.load_toggles_from_ui_common();
    }

    pub fn set_mode(&mut self, mode: WindowMode) {
        self.draft_mode = mode;
    }

    /// Reads `[Resolutions]` `Count` / `Name_n` (`0xa6e77a63`); keeps the built-in list when absent or empty.
    pub fn load_resolutions_from_screen(&mut self, screen: &OpenScreen) {
        let Some(id) = screen.tree.find("Resolutions") else {
            return;
        };
        let Some(widget) = screen.tree.widget(id) else {
            return;
        };
        let count = widget.props.get_i32("Count").unwrap_or(0).max(0);
        let parsed: Vec<(u32, u32)> = (0..count)
            .filter_map(|n| widget.props.get_text(&format!("Name_{n}")))
            .filter_map(|name| jx2_app::config::parse_resolution(&name))
            .collect();
        if !parsed.is_empty() {
            self.resolutions = parsed;
        }
    }

    /// Selects the next entry of `resolutions`, wrapping; an unknown draft jumps to the first entry.
    pub fn cycle_resolution(&mut self) {
        let next = self
            .resolutions
            .iter()
            .position(|r| *r == self.draft_resolution)
            .map_or(0, |idx| (idx + 1) % self.resolutions.len());
        self.draft_resolution = self.resolutions[next];
    }

    /// `BtnDefaultMode`: windowed, `1024x768`, volume `100`.
    pub fn reset_defaults(&mut self) {
        self.draft_mode = WindowMode::Windowed;
        self.draft_resolution = RESOLUTION_1024X768;
        self.draft_volume = 100;
        self.draft_music_volume = 100;
        self.draft_sfx_volume = 100;
        self.draft_ambient_volume = 100;
    }

    pub fn toggle_resolution_dropdown(&mut self) {
        self.resolution_dropdown_open = !self.resolution_dropdown_open;
    }

    pub fn is_resolution_dropdown_open(&self) -> bool {
        self.resolution_dropdown_open
    }

    pub fn select_resolution_index(&mut self, idx: usize) -> bool {
        if let Some(&res) = self.resolutions.get(idx) {
            self.draft_resolution = res;
            self.resolution_dropdown_open = false;
            return true;
        }
        false
    }

    pub fn resolutions(&self) -> &[(u32, u32)] {
        &self.resolutions
    }

    pub fn music_volume(&self) -> u8 {
        self.draft_music_volume
    }

    pub fn sfx_volume(&self) -> u8 {
        self.draft_sfx_volume
    }

    pub fn adjust_music_volume(&mut self, delta: i16) {
        self.draft_music_volume = i16::from(self.draft_music_volume)
            .saturating_add(delta)
            .clamp(0, 100) as u8;
    }

    pub fn adjust_sfx_volume(&mut self, delta: i16) {
        self.draft_sfx_volume = i16::from(self.draft_sfx_volume)
            .saturating_add(delta)
            .clamp(0, 100) as u8;
    }

    #[must_use]
    pub fn ambient_volume(&self) -> u8 {
        self.draft_ambient_volume
    }

    pub fn adjust_ambient_volume(&mut self, delta: i16) {
        self.draft_ambient_volume = i16::from(self.draft_ambient_volume)
            .saturating_add(delta)
            .clamp(0, 100) as u8;
    }

    pub fn set_ambient_volume(&mut self, value: u8) {
        self.draft_ambient_volume = value.min(100);
    }

    pub fn handle_script_token(&mut self, token: &str) -> bool {
        match token {
            SCRIPT_OPT_MUSIC_DEC => self.adjust_music_volume(-10),
            SCRIPT_OPT_MUSIC_INC => self.adjust_music_volume(10),
            SCRIPT_OPT_SFX_DEC => self.adjust_sfx_volume(-10),
            SCRIPT_OPT_SFX_INC => self.adjust_sfx_volume(10),
            SCRIPT_OPT_AMBIENT_DEC => self.adjust_ambient_volume(-10),
            SCRIPT_OPT_AMBIENT_INC => self.adjust_ambient_volume(10),
            SCRIPT_OPT_TOGGLE_HIDE_NEAR => self.hide_near_player = !self.hide_near_player,
            SCRIPT_OPT_TOGGLE_EXCHANGE => self.allow_exchange = !self.allow_exchange,
            SCRIPT_OPT_TOGGLE_LIGHT => self.light_switch = !self.light_switch,
            SCRIPT_OPT_TOGGLE_OUTFITS => self.show_outfits = !self.show_outfits,
            SCRIPT_OPT_TOGGLE_ENHANCE => self.show_enhance = !self.show_enhance,
            SCRIPT_OPT_TOGGLE_GAME_HELP => self.game_help = !self.game_help,
            _ => return false,
        }
        true
    }

    pub fn adjust_volume(&mut self, delta: i16) {
        // See docs/evidence/audio-director-bus-and-positional-sfx.md §2.4: keep Master independent of Sfx.
        self.draft_volume = i16::from(self.draft_volume)
            .saturating_add(delta)
            .clamp(0, 100) as u8;
    }

    pub(crate) fn sync_volume_from_scrolls(&mut self, screen: &OpenScreen) -> bool {
        let mut changed = false;
        for (bar_name, vol_ref) in [
            ("ScrollMusic", &mut self.draft_music_volume),
            ("ScrollSound", &mut self.draft_sfx_volume),
        ] {
            let Some(bar_id) = screen.tree.find(bar_name) else {
                continue;
            };
            let Some(model) = screen.scrolls().model(bar_id) else {
                continue;
            };
            let max_pos = model.max_pos();
            if max_pos <= model.min {
                continue;
            }
            let span = max_pos - model.min;
            let expected_pos = model.min + (i32::from(*vol_ref) * span + 50) / 100;
            if model.pos != expected_pos {
                let rel = model.pos - model.min;
                *vol_ref = ((rel * 100 + span / 2) / span).clamp(0, 100) as u8;
                changed = true;
            }
        }
        changed
    }

    pub fn discard(&mut self) {
        self.status.clear();
    }

    pub fn apply(&mut self, sink: Option<&mut dyn SettingsSink>) -> bool {
        let Some(s) = sink else {
            self.status = "SETTINGS UNAVAILABLE".to_string();
            return false;
        };
        match s.apply_and_save(self.draft_mode, self.draft_resolution, self.draft_volume) {
            Ok(()) => {
                s.apply_audio_buses(self.draft_music_volume, self.draft_sfx_volume);
                if let Some(path) = self.ui_common_ini_path.as_deref() {
                    let mut ui_common = UiCommonConfig::load_or_default(path);
                    for (idx, flag) in [
                        self.hide_near_player,
                        self.allow_exchange,
                        self.light_switch,
                        self.show_outfits,
                        self.show_enhance,
                        self.game_help,
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        ui_common.set_option(idx, u8::from(flag));
                    }
                    if let Err(err) = ui_common.save_atomic(path) {
                        self.status = format!("SAVE FAILED: {err}");
                        return false;
                    }
                }
                s.apply_ambient_bus(self.draft_ambient_volume);
                self.status.clear();
                true
            }
            Err(msg) => {
                self.status = msg;
                false
            }
        }
    }

    pub fn sync_widgets(&self, screen: &mut OpenScreen) {
        let mode_label = match self.draft_mode {
            WindowMode::Windowed => "MODE: WINDOWED",
            WindowMode::Borderless => "MODE: BORDERLESS",
            WindowMode::ExclusiveFullscreen => "MODE: FULLSCREEN",
        };
        set_text(screen, "ModeLabel", mode_label);
        let vol_label = format!("VOLUME: {}", self.draft_volume);
        set_text(screen, "VolLabel", &vol_label);
        set_text(
            screen,
            "AmbientLabel",
            &format!("AMBIENT: {}", self.draft_ambient_volume),
        );
        set_text(
            screen,
            "BtnResolution",
            &format!(
                "Độ phân giải {}x{}",
                self.draft_resolution.0, self.draft_resolution.1
            ),
        );
        set_text(
            screen,
            "ResLabel",
            &format!(
                "RES: {}x{}",
                self.draft_resolution.0, self.draft_resolution.1
            ),
        );
        set_text(screen, "StatusText", self.status.as_str());

        let is_windowed = self.draft_mode == WindowMode::Windowed;
        if let Some(id) = screen.tree.find("BtnWindowMode") {
            screen.set_button_checked(id, is_windowed);
        }
        if let Some(id) = screen.tree.find("BtnFullScreenMode") {
            screen.set_button_checked(id, !is_windowed);
        }
        for (bar_name, vol) in [
            ("ScrollMusic", self.draft_music_volume),
            ("ScrollSound", self.draft_sfx_volume),
        ] {
            let Some(bar_id) = screen.tree.find(bar_name) else {
                continue;
            };
            let target_pos = screen.scrolls().model(bar_id).map(|model| {
                let span = (model.max_pos() - model.min).max(0);
                model.min + (i32::from(vol) * span + 50) / 100
            });
            if let Some(pos) = target_pos {
                screen.set_scroll_pos(bar_id, pos, None);
            }
        }
        for (name, checked) in [
            ("BtnHideNearPlayer", self.hide_near_player),
            ("BtnAllowExchange", self.allow_exchange),
            ("BtnLightSwitch", self.light_switch),
            ("BtnShowOutfits", self.show_outfits),
            ("BtnShowEnhance", self.show_enhance),
            ("BtnGameHelp", self.game_help),
        ] {
            if let Some(id) = screen.tree.find(name) {
                screen.set_button_checked(id, checked);
            }
        }
    }

    fn resolution_dropdown_item_rects(&self, screen: &OpenScreen) -> Vec<RectI> {
        if !self.resolution_dropdown_open || self.resolutions.is_empty() {
            return Vec::new();
        }
        let anchor_id = screen
            .tree
            .find("BtnResolution")
            .or_else(|| screen.tree.find("ResNextBtn"))
            .or_else(|| screen.tree.find("ResLabel"))
            .unwrap_or(screen.root);
        let anchor_rect = screen
            .tree
            .widget(anchor_id)
            .map(|w| w.absolute)
            .unwrap_or_else(|| RectI::new(220, 140, 160, 24));
        let item_w = anchor_rect.width.max(120);
        let item_h = 22;
        let base_y = anchor_rect.y + anchor_rect.height + 2;
        (0..self.resolutions.len())
            .map(|idx| {
                RectI::new(
                    anchor_rect.x,
                    base_y + (idx as i32) * item_h,
                    item_w,
                    item_h,
                )
            })
            .collect()
    }

    pub fn handle_resolution_dropdown_click(&mut self, screen: &OpenScreen, pos: PointI) -> bool {
        if !self.resolution_dropdown_open {
            return false;
        }
        let rects = self.resolution_dropdown_item_rects(screen);
        for (idx, rect) in rects.into_iter().enumerate() {
            if rect.contains(pos) {
                return self.select_resolution_index(idx);
            }
        }
        false
    }

    pub(crate) fn draw_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        viewport: (i32, i32),
    ) {
        if !has_legacy_sprite(screen) {
            let _ = prepend_panel_background(
                screen,
                part,
                viewport,
                [20, 24, 34, 240],
                [120, 130, 150, 255],
            );
        }
        if self.resolution_dropdown_open {
            let rects = self.resolution_dropdown_item_rects(screen);
            let scissor = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
            for (idx, rect) in rects.into_iter().enumerate() {
                let Some(&(w, h)) = self.resolutions.get(idx) else {
                    continue;
                };
                let is_selected = (w, h) == self.draft_resolution;
                let (fill, border, color) = if is_selected {
                    ([56, 86, 132, 245], [255, 216, 128, 255], [255, 240, 192])
                } else {
                    ([24, 28, 40, 240], [100, 112, 136, 255], [230, 236, 246])
                };
                append_solid_box(part, screen.root, rect, fill, border, scissor);
                part.items.push(DrawItem::Text(UiTextCmd {
                    widget: screen.root,
                    text: std::sync::Arc::from(format!("{w}x{h}")),
                    font: 12,
                    color,
                    border: None,
                    rect,
                    h_align: 1,
                    v_align: 1,
                    multiline: false,
                    row_space: 0,
                    scissor,
                }));
                part.stats.texts += 1;
            }
        }
    }
}

fn set_text(screen: &mut OpenScreen, name: &str, text: &str) {
    if let Some(id) = screen.tree.find(name) {
        if let Some(widget) = screen.tree.widget_mut(id) {
            widget.props.insert("$Text", RawValue::text(text));
        }
    }
}

pub(crate) fn bind_legacy_system_menu_widgets(screen: &mut OpenScreen) {
    if screen.hash != LEGACY_SYSTEM_MENU_HASH {
        return;
    }
    bind_legacy_widget(screen, "Title", WndClass::WndText, None);
    bind_legacy_widget(
        screen,
        "Options",
        WndClass::WndLabeledBtn,
        Some("OpenOptions()"),
    );
    bind_legacy_widget(
        screen,
        "ExitToSelGame",
        WndClass::WndLabeledBtn,
        Some("ExitToSelGame()"),
    );
    bind_legacy_widget(
        screen,
        "Trusteeship",
        WndClass::WndLabeledBtn,
        Some(SCRIPT_SYS_TRUSTEESHIP),
    );
    bind_legacy_widget(
        screen,
        "ExitGame",
        WndClass::WndLabeledBtn,
        Some("ExitGame()"),
    );
    bind_legacy_widget(
        screen,
        "Cancel",
        WndClass::WndLabeledBtn,
        Some("CloseSystemMenu()"),
    );
}

pub(crate) fn bind_legacy_options_widgets(screen: &mut OpenScreen) {
    if screen.hash != LEGACY_OPTIONS_HASH {
        return;
    }
    bind_legacy_widget(screen, "Title", WndClass::WndText, None);
    let mut resized = false;
    for (name, min_w, min_h) in [("TxtWindowMode", 68, 14), ("TxtScreenMode_0", 100, 14)] {
        if let Some(id) = screen.tree.find(name) {
            if let Some(widget) = screen.tree.widget_mut(id) {
                if widget.local.width <= 0 || widget.local.height <= 0 {
                    widget.local.width = widget.local.width.max(min_w);
                    widget.local.height = widget.local.height.max(min_h);
                    resized = true;
                }
            }
        }
    }
    if resized {
        screen.tree.reflow();
    }
    for bar in ["ScrollMusic", "ScrollSound"] {
        bind_legacy_widget(screen, bar, WndClass::WndScrollBar, None);
    }
    for thumb in ["ScrollMusic_Btn", "ScrollSound_Btn"] {
        bind_legacy_widget(screen, thumb, WndClass::WndButton, None);
    }
    bind_legacy_widget(
        screen,
        "BtnWindowMode",
        WndClass::WndButton,
        Some(SCRIPT_OPT_MODE_WINDOWED),
    );
    bind_legacy_widget(
        screen,
        "BtnFullScreenMode",
        WndClass::WndButton,
        Some(SCRIPT_OPT_MODE_BORDERLESS),
    );
    bind_legacy_widget(
        screen,
        "BtnMusicDown",
        WndClass::WndButton,
        Some(SCRIPT_OPT_MUSIC_DEC),
    );
    bind_legacy_widget(
        screen,
        "BtnMusicUp",
        WndClass::WndButton,
        Some(SCRIPT_OPT_MUSIC_INC),
    );
    bind_legacy_widget(
        screen,
        "BtnSoundDown",
        WndClass::WndButton,
        Some(SCRIPT_OPT_SFX_DEC),
    );
    bind_legacy_widget(
        screen,
        "BtnSoundUp",
        WndClass::WndButton,
        Some(SCRIPT_OPT_SFX_INC),
    );
    bind_legacy_widget(
        screen,
        "BtnOk",
        WndClass::WndLabeledBtn,
        Some(SCRIPT_OPT_APPLY),
    );
    for name in ["BtnCancel", "BtnClose"] {
        bind_legacy_widget(
            screen,
            name,
            WndClass::WndLabeledBtn,
            Some(SCRIPT_OPT_CANCEL),
        );
    }
    bind_legacy_widget(
        screen,
        "BtnResolution",
        WndClass::WndPureTextBtn,
        Some(SCRIPT_OPT_POP_MENU),
    );
    bind_legacy_widget(
        screen,
        "BtnPopMenu",
        WndClass::WndButton,
        Some(SCRIPT_OPT_POP_MENU),
    );
    bind_legacy_widget(
        screen,
        "BtnDefaultMode",
        WndClass::WndLabeledBtn,
        Some(SCRIPT_OPT_DEFAULT),
    );
    for (name, script) in [
        ("BtnHideNearPlayer", SCRIPT_OPT_TOGGLE_HIDE_NEAR),
        ("BtnAllowExchange", SCRIPT_OPT_TOGGLE_EXCHANGE),
        ("BtnLightSwitch", SCRIPT_OPT_TOGGLE_LIGHT),
        ("BtnShowOutfits", SCRIPT_OPT_TOGGLE_OUTFITS),
        ("BtnShowEnhance", SCRIPT_OPT_TOGGLE_ENHANCE),
        ("BtnGameHelp", SCRIPT_OPT_TOGGLE_GAME_HELP),
        ("BtnHelp", SCRIPT_OPT_HELP),
    ] {
        bind_legacy_widget(screen, name, WndClass::WndButton, Some(script));
        if let Some(id) = screen.tree.find(name) {
            if let Some(widget) = screen.tree.widget_mut(id) {
                widget.flags.remove(WidgetFlags::DISABLED);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::{DawnUiShell, LayoutLoader};

    #[test]
    fn resolution_dropdown_renders_and_handles_clicks() {
        let mut opts = OptionsScreen::default();
        let doc = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=100\nTop=100\nWidth=360\nHeight=260\n\
              [BtnResolution]\n._WndType=WndPureTextBtn\n._Parent=Main\nLeft=20\nTop=60\nWidth=160\nHeight=24\nImage=\\Ui\\dummy.spr\n",
            LEGACY_OPTIONS_HASH,
        );
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![doc]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_OPTIONS_HASH));
        let screen = &shell.screens()[0];

        opts.toggle_resolution_dropdown();
        let mut draw = DrawList::default();
        opts.draw_overlay(screen, &mut draw, (800, 600));
        assert!(
            draw.texts().any(|t| t.text.as_ref() == "800x600"),
            "dropdown must render resolution entries even with legacy sprites"
        );
        assert!(draw.stats.quads > 0 && draw.stats.texts > 0);

        let first_rect = opts.resolution_dropdown_item_rects(screen)[0];
        let click_pos = PointI::new(first_rect.x + 10, first_rect.y + 10);
        assert!(opts.handle_resolution_dropdown_click(screen, click_pos));
        assert!(!opts.is_resolution_dropdown_open());
        assert_eq!(opts.resolutions()[0], (800, 600));
    }

    #[test]
    fn sync_volume_from_scrolls_leaves_master_independent() {
        let doc = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=300\nHeight=200\n\
              [ScrollMusic]\n._WndType=WndScrollBar\n._Parent=Main\nLeft=10\nTop=20\nWidth=100\nHeight=16\nMin=0\nMax=100\nPageSize=1\n\
              [ScrollSound]\n._WndType=WndScrollBar\n._Parent=Main\nLeft=10\nTop=50\nWidth=100\nHeight=16\nMin=0\nMax=100\nPageSize=1\n",
            LEGACY_OPTIONS_HASH,
        );
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![doc]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_OPTIONS_HASH));
        let screen = &mut shell.screens_mut()[0];
        bind_legacy_options_widgets(screen);
        let sound_id = screen.tree.find("ScrollSound").expect("ScrollSound");
        screen.set_scroll_range(sound_id, 0, 100, 1, 25, None);

        let mut opts = OptionsScreen::default();
        opts.adjust_volume(-20);
        assert!(opts.sync_volume_from_scrolls(screen));
        assert_eq!(opts.sfx_volume(), 25);
        assert_eq!(opts.draft_volume, 80);
    }

    #[test]
    fn legacy_options_binds_music_and_help_scripts() {
        let doc = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=400\nHeight=300\n\
              [BtnMusicDown]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=20\nHeight=20\n\
              [BtnMusicUp]\n._WndType=WndButton\n._Parent=Main\nLeft=40\nTop=10\nWidth=20\nHeight=20\n\
              [BtnGameHelp]\n._WndType=WndButton\n._Parent=Main\nLeft=70\nTop=10\nWidth=20\nHeight=20\n\
              [BtnHelp]\n._WndType=WndButton\n._Parent=Main\nLeft=100\nTop=10\nWidth=20\nHeight=20\n",
            LEGACY_OPTIONS_HASH,
        );
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![doc]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_OPTIONS_HASH));
        let screen = &mut shell.screens_mut()[0];
        bind_legacy_options_widgets(screen);
        for (name, expected) in [
            ("BtnMusicDown", SCRIPT_OPT_MUSIC_DEC),
            ("BtnMusicUp", SCRIPT_OPT_MUSIC_INC),
            ("BtnGameHelp", SCRIPT_OPT_TOGGLE_GAME_HELP),
            ("BtnHelp", SCRIPT_OPT_HELP),
        ] {
            let id = screen.tree.find(name).expect(name);
            assert_eq!(
                screen
                    .tree
                    .widget(id)
                    .expect("widget")
                    .props
                    .get_text("Script")
                    .as_deref(),
                Some(expected)
            );
        }
    }
}
