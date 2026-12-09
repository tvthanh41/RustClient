use std::path::PathBuf;

use jx2_app::config::{AppConfig, WindowMode, LEGACY_RESOLUTIONS, RESOLUTION_1024X768};
use jx2_audio::{AudioEngine, Bus, DEFAULT_RAMP};
use jx2_ui::layout::{RawValue, WndClass};
use jx2_ui::tree::WidgetFlags;
use jx2_ui::{parse_layout, DrawList, LayoutDoc, OpenScreen};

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
pub const SCRIPT_OPT_DEFAULT: &str = "OptDefault()";

const OPTIONS_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=220\n\
Top=140\n\
Width=360\n\
Height=300\n\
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
[ResLabel]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=16\n\
Top=146\n\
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
Top=142\n\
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
Top=194\n\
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
Top=194\n\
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
Top=240\n\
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
    draft_volume: u8,
    status: String,
}

impl Default for OptionsScreen {
    fn default() -> Self {
        Self {
            draft_mode: WindowMode::Windowed,
            draft_resolution: RESOLUTION_1024X768,
            resolutions: LEGACY_RESOLUTIONS.to_vec(),
            draft_volume: 100,
            status: String::new(),
        }
    }
}

impl OptionsScreen {
    pub fn open_from(&mut self, sink: Option<&dyn SettingsSink>) {
        match sink {
            Some(s) => {
                self.draft_mode = s.window_mode();
                self.draft_resolution = s.resolution();
                self.draft_volume = s.master_volume().min(100);
            }
            None => {
                self.draft_mode = WindowMode::Windowed;
                self.draft_resolution = RESOLUTION_1024X768;
                self.draft_volume = 100;
            }
        }
        self.status.clear();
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
    }

    pub fn adjust_volume(&mut self, delta: i16) {
        self.draft_volume = i16::from(self.draft_volume)
            .saturating_add(delta)
            .clamp(0, 100) as u8;
    }

    pub(crate) fn sync_volume_from_scrolls(&mut self, screen: &OpenScreen) -> bool {
        for bar_name in ["ScrollMusic", "ScrollSound"] {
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
            let expected_pos = model.min + (i32::from(self.draft_volume) * span + 50) / 100;
            if model.pos != expected_pos {
                let rel = model.pos - model.min;
                self.draft_volume = ((rel * 100 + span / 2) / span).clamp(0, 100) as u8;
                return true;
            }
        }
        false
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
        for bar_name in ["ScrollMusic", "ScrollSound"] {
            let Some(bar_id) = screen.tree.find(bar_name) else {
                continue;
            };
            let target_pos = screen.scrolls().model(bar_id).map(|model| {
                let span = (model.max_pos() - model.min).max(0);
                model.min + (i32::from(self.draft_volume) * span + 50) / 100
            });
            if let Some(pos) = target_pos {
                screen.set_scroll_pos(bar_id, pos, None);
            }
        }
    }

    pub(crate) fn draw_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        viewport: (i32, i32),
    ) {
        if has_legacy_sprite(screen) {
            return;
        }
        let _ = prepend_panel_background(
            screen,
            part,
            viewport,
            [20, 24, 34, 240],
            [120, 130, 150, 255],
        );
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
    bind_legacy_widget(screen, "Trusteeship", WndClass::WndLabeledBtn, None);
    if let Some(id) = screen.tree.find("Trusteeship") {
        if let Some(widget) = screen.tree.widget_mut(id) {
            widget.flags.set(WidgetFlags::DISABLED, true);
        }
    }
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
    for name in ["BtnMusicDown", "BtnSoundDown"] {
        bind_legacy_widget(screen, name, WndClass::WndButton, Some(SCRIPT_OPT_VOL_DEC));
    }
    for name in ["BtnMusicUp", "BtnSoundUp"] {
        bind_legacy_widget(screen, name, WndClass::WndButton, Some(SCRIPT_OPT_VOL_INC));
    }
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
        Some(SCRIPT_OPT_RES_NEXT),
    );
    bind_legacy_widget(
        screen,
        "BtnPopMenu",
        WndClass::WndButton,
        Some(SCRIPT_OPT_RES_NEXT),
    );
    bind_legacy_widget(
        screen,
        "BtnDefaultMode",
        WndClass::WndLabeledBtn,
        Some(SCRIPT_OPT_DEFAULT),
    );
    // U-10: unbacked gameplay/graphics/help controls remain disabled until OptionsScreen models them.
    for name in [
        "BtnHideNearPlayer",
        "BtnAllowExchange",
        "BtnLightSwitch",
        "BtnShowOutfits",
        "BtnShowEnhance",
        "BtnGameHelp",
        "BtnHelp",
    ] {
        if let Some(id) = screen.tree.find(name) {
            if let Some(widget) = screen.tree.widget_mut(id) {
                widget.flags.set(WidgetFlags::DISABLED, true);
            }
        }
    }
}
