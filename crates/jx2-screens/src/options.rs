use std::path::PathBuf;

use jx2_app::config::{AppConfig, WindowMode};
use jx2_audio::{AudioEngine, Bus, DEFAULT_RAMP};
use jx2_ui::layout::RawValue;
use jx2_ui::{parse_layout, DrawList, LayoutDoc, OpenScreen};

use crate::role_select::prepend_panel_background;

pub const OPTIONS_SCREEN_HASH: u32 = 0x4A58_350A;

pub const SCRIPT_OPT_MODE_WINDOWED: &str = "OptModeWindowed()";
pub const SCRIPT_OPT_MODE_BORDERLESS: &str = "OptModeBorderless()";
pub const SCRIPT_OPT_VOL_DEC: &str = "OptVolDec()";
pub const SCRIPT_OPT_VOL_INC: &str = "OptVolInc()";
pub const SCRIPT_OPT_APPLY: &str = "OptApply()";
pub const SCRIPT_OPT_CANCEL: &str = "OptCancel()";

#[allow(dead_code)] // TODO(FEAT-15-14-02): wired into ScreenHost in TASK-15-14-02.
const OPTIONS_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=220\n\
Top=140\n\
Width=360\n\
Height=260\n\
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
[ApplyBtn]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=16\n\
Top=162\n\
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
Top=162\n\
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
Top=208\n\
Width=328\n\
Height=24\n\
Font=12\n\
Color=255,255,255\n\
$Text=\n\
";

#[allow(dead_code)] // TODO(FEAT-15-14-02): wired into ScreenHost in TASK-15-14-02.
pub(crate) fn options_layout() -> LayoutDoc {
    parse_layout(OPTIONS_INI, OPTIONS_SCREEN_HASH)
}

/// Persistence and live-state boundary for [`OptionsScreen`].
pub trait SettingsSink {
    fn window_mode(&self) -> WindowMode;
    fn master_volume(&self) -> u8;
    fn apply_and_save(&mut self, mode: WindowMode, master_volume: u8) -> Result<(), String>;
}

/// Live [`SettingsSink`] backed by `config.ini`, `AudioEngine`, and a window-mode callback.
pub struct LiveSettingsSink<F: FnMut(WindowMode)> {
    config: AppConfig,
    config_path: PathBuf,
    audio: AudioEngine,
    apply_window: F,
}

impl<F: FnMut(WindowMode)> LiveSettingsSink<F> {
    pub fn new(
        config: AppConfig,
        config_path: PathBuf,
        audio: AudioEngine,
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

impl<F: FnMut(WindowMode)> SettingsSink for LiveSettingsSink<F> {
    fn window_mode(&self) -> WindowMode {
        self.config.mode
    }

    fn master_volume(&self) -> u8 {
        self.audio.volume(Bus::Master)
    }

    fn apply_and_save(&mut self, mode: WindowMode, master_volume: u8) -> Result<(), String> {
        let prev_mode = self.config.mode;
        let prev_vol = self.audio.volume(Bus::Master);
        let vol = master_volume.min(100);

        // Refresh from disk before mutating so unrelated INI sections (e.g. [login]) survive.
        if self.config_path.is_file() {
            self.config =
                AppConfig::from_file(&self.config_path).unwrap_or_else(|_| self.config.clone());
        }
        let mut prev_config = self.config.clone();
        prev_config.mode = prev_mode;

        (self.apply_window)(mode);
        self.config.mode = mode;
        self.audio.set_volume(Bus::Master, vol);
        // Complete the 40ms mixer ramp without advancing past the 1s debounce flush.
        self.audio.update(DEFAULT_RAMP);

        if let Err(e) = self.config.save_to_file(&self.config_path) {
            (self.apply_window)(prev_mode);
            self.config = prev_config;
            self.audio.set_volume(Bus::Master, prev_vol);
            self.audio.update(DEFAULT_RAMP);
            return Err(format!("SAVE FAILED: {e}"));
        }

        if let Err(e) = self.audio.save_config() {
            self.config = prev_config;
            let _ = self.config.save_to_file(&self.config_path);
            (self.apply_window)(prev_mode);
            self.audio.set_volume(Bus::Master, prev_vol);
            self.audio.update(DEFAULT_RAMP);
            return Err(format!("SAVE FAILED: {e}"));
        }

        Ok(())
    }
}

/// Draft state and widget synchronization for the in-game Options overlay.
#[derive(Debug, Clone)]
pub struct OptionsScreen {
    draft_mode: WindowMode,
    draft_volume: u8,
    status: String,
}

impl Default for OptionsScreen {
    fn default() -> Self {
        Self {
            draft_mode: WindowMode::Windowed,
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
                self.draft_volume = s.master_volume().min(100);
            }
            None => {
                self.draft_mode = WindowMode::Windowed;
                self.draft_volume = 100;
            }
        }
        self.status.clear();
    }

    pub fn set_mode(&mut self, mode: WindowMode) {
        self.draft_mode = mode;
    }

    pub fn adjust_volume(&mut self, delta: i16) {
        self.draft_volume = i16::from(self.draft_volume)
            .saturating_add(delta)
            .clamp(0, 100) as u8;
    }

    pub fn discard(&mut self) {
        self.status.clear();
    }

    pub fn apply(&mut self, sink: Option<&mut dyn SettingsSink>) -> bool {
        let Some(s) = sink else {
            self.status = "SETTINGS UNAVAILABLE".to_string();
            return false;
        };
        match s.apply_and_save(self.draft_mode, self.draft_volume) {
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
        set_text(screen, "StatusText", self.status.as_str());
    }

    #[allow(dead_code)] // TODO(FEAT-15-14-02): wired into ScreenHost in TASK-15-14-02.
    pub(crate) fn draw_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        viewport: (i32, i32),
    ) {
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
