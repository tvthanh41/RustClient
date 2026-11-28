use jx2_app::input::{InputEvent, InputPipeline, VirtualCanvas};
use jx2_app::keycodes::KeyCode;
use jx2_text::{
    font::{AsfAlphaMode, AsfFont, FontSet},
    TextError,
};
use jx2_ui::widgets::{MemoryClipboard, TextMetrics};
use jx2_ui::{
    parse_layout, DawnUiShell, DrawList, LayoutLoader, PointI, ShellResult, UiAction, UiEvent,
};
use winit::event::WindowEvent;

pub const STARTUP_HASH: u32 = 0x4A58_3501;
pub(crate) const SYSTEM_MENU_HASH: u32 = 0x4A58_3502;

const CLOSE_STARTUP_SCRIPT: &str = "CloseStartup()";

const STARTUP_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=24\n\
Top=24\n\
Width=320\n\
Height=112\n\
\n\
[Heading]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=16\n\
Top=12\n\
Width=280\n\
Height=20\n\
Font=12\n\
$Text=READY\n\
\n\
[Close]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=16\n\
Top=48\n\
Width=128\n\
Height=32\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=CLOSE\n\
Script=CloseStartup()\n";

pub(crate) fn system_menu_layout() -> jx2_ui::LayoutDoc {
    let ini = br#"[Main]
._WndType=WndWindow
Left=48
Top=40
Width=224
Height=88
[Title]
._WndType=WndText
._Parent=Main
Left=16
Top=12
Width=192
Height=20
Color=255,255,255
Font=12
$Text=SYSTEM MENU
[ResumeHint]
._WndType=WndText
._Parent=Main
Left=16
Top=44
Width=192
Height=20
Color=232,232,232
Font=12
$Text=ESC TO RESUME
"#;
    jx2_ui::parse_layout(ini, SYSTEM_MENU_HASH)
}

pub fn startup_shell(viewport: (u32, u32)) -> DawnUiShell {
    let (w, h) = (viewport.0.max(1), viewport.1.max(1));
    let doc = parse_layout(STARTUP_INI, STARTUP_HASH);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc, system_menu_layout()]),
        (w as i32, h as i32),
        Box::new(MemoryClipboard::default()),
    );
    let _ = shell.open(STARTUP_HASH);
    shell
}

pub struct ScreenHost {
    shell: DawnUiShell,
    input: InputPipeline,
    last_cursor: PointI,
}

impl ScreenHost {
    pub fn new(viewport: (u32, u32), mut shell: DawnUiShell) -> Self {
        let (w, h) = (viewport.0.max(1), viewport.1.max(1));
        shell.resize((w as i32, h as i32));
        let input = InputPipeline::new(VirtualCanvas::new(w as f32, h as f32), w, h);
        Self {
            shell,
            input,
            last_cursor: PointI::new(0, 0),
        }
    }

    pub fn handle_window_event(
        &mut self,
        event: &WindowEvent,
        now_ms: u32,
        metrics: &dyn TextMetrics,
    ) -> ShellResult {
        if let WindowEvent::Resized(size) = event {
            if size.width == 0 || size.height == 0 {
                return ShellResult::default();
            }
            self.input
                .set_canvas(VirtualCanvas::new(size.width as f32, size.height as f32));
            let _ = self.input.handle_window_event(event);
            self.input.drain_events().for_each(drop);
            self.shell.resize((size.width as i32, size.height as i32));
            return ShellResult {
                redraw: true,
                ..ShellResult::default()
            };
        }

        let maybe = self.input.handle_window_event(event);
        self.input.drain_events().for_each(drop);
        match maybe {
            Some(input_event) => self.handle_input(&input_event, now_ms, metrics),
            None => ShellResult::default(),
        }
    }

    pub fn handle_input(
        &mut self,
        event: &InputEvent,
        now_ms: u32,
        metrics: &dyn TextMetrics,
    ) -> ShellResult {
        if matches!(
            event,
            InputEvent::KeyDown {
                code: KeyCode::Escape,
                is_repeat: true
            }
        ) {
            return ShellResult {
                consumed: true,
                ..ShellResult::default()
            };
        }

        if let InputEvent::MouseMove { logical, .. }
        | InputEvent::MouseDown { logical, .. }
        | InputEvent::MouseUp { logical, .. } = event
        {
            self.last_cursor = PointI::from(*logical);
        }

        let Some(ui_event) = UiEvent::from_input_with_modifiers(
            event,
            self.last_cursor,
            self.input.state().modifiers(),
        ) else {
            return ShellResult::default();
        };
        let fresh_escape = matches!(
            event,
            InputEvent::KeyDown {
                code: KeyCode::Escape,
                is_repeat: false
            }
        );
        let stack_was_empty = self.shell.screens().is_empty();
        let mut result = self.shell.handle_with(&ui_event, now_ms, metrics);

        let _ = self.shell.drain_scripts();
        let close_startup = result
            .actions
            .iter()
            .any(|action| matches!(action, UiAction::RunScript(s) if s == CLOSE_STARTUP_SCRIPT));
        if close_startup {
            if let Some(top) = self.shell.screens().last() {
                if top.hash == STARTUP_HASH {
                    let id = top.id;
                    let closed = self.shell.close(id);
                    result.closed = closed;
                    result.consumed = true;
                    result.redraw = true;
                }
            }
        }
        result.actions.retain(
            |action| !matches!(action, UiAction::RunScript(s) if s == CLOSE_STARTUP_SCRIPT),
        );
        result.scripts.retain(|s| s != CLOSE_STARTUP_SCRIPT);

        if fresh_escape
            && stack_was_empty
            && !result.consumed
            && self.shell.open_modal(SYSTEM_MENU_HASH)
        {
            result.opened = Some(SYSTEM_MENU_HASH);
            result.consumed = true;
            result.redraw = true;
        }
        result
    }

    pub fn tick(&mut self, now_ms: u32) {
        let _ = self.shell.tick(now_ms);
    }

    pub fn draw_list(&self, now_ms: u32, metrics: &dyn TextMetrics) -> DrawList {
        self.shell.draw_list_with(now_ms, metrics)
    }

    pub fn shell(&self) -> &DawnUiShell {
        &self.shell
    }
}

fn glyph_rows(code: u8) -> Option<[u8; 7]> {
    let ch = match code {
        b'a'..=b'z' => code - 32,
        _ => code,
    };
    let rows = match ch {
        b'A' => [14, 17, 17, 31, 17, 17, 17],
        b'B' => [30, 17, 17, 30, 17, 17, 30],
        b'C' => [14, 17, 16, 16, 16, 17, 14],
        b'D' => [30, 17, 17, 17, 17, 17, 30],
        b'E' => [31, 16, 16, 30, 16, 16, 31],
        b'F' => [31, 16, 16, 30, 16, 16, 16],
        b'G' => [14, 17, 16, 23, 17, 17, 15],
        b'H' => [17, 17, 17, 31, 17, 17, 17],
        b'I' => [14, 4, 4, 4, 4, 4, 14],
        b'J' => [7, 2, 2, 2, 2, 18, 12],
        b'K' => [17, 18, 20, 24, 20, 18, 17],
        b'L' => [16, 16, 16, 16, 16, 16, 31],
        b'M' => [17, 27, 21, 21, 17, 17, 17],
        b'N' => [17, 25, 21, 19, 17, 17, 17],
        b'O' => [14, 17, 17, 17, 17, 17, 14],
        b'P' => [30, 17, 17, 30, 16, 16, 16],
        b'Q' => [14, 17, 17, 17, 21, 18, 13],
        b'R' => [30, 17, 17, 30, 20, 18, 17],
        b'S' => [15, 16, 16, 14, 1, 1, 30],
        b'T' => [31, 4, 4, 4, 4, 4, 4],
        b'U' => [17, 17, 17, 17, 17, 17, 14],
        b'V' => [17, 17, 17, 17, 17, 10, 4],
        b'W' => [17, 17, 17, 21, 21, 27, 17],
        b'X' => [17, 17, 10, 4, 10, 17, 17],
        b'Y' => [17, 17, 10, 4, 4, 4, 4],
        b'Z' => [31, 1, 2, 4, 8, 16, 31],
        b'0' => [14, 17, 19, 21, 25, 17, 14],
        b'1' => [4, 12, 4, 4, 4, 4, 14],
        b'2' => [14, 17, 1, 2, 4, 8, 31],
        b'3' => [30, 1, 1, 14, 1, 1, 30],
        b'4' => [2, 6, 10, 18, 31, 2, 2],
        b'5' => [31, 16, 16, 30, 1, 1, 30],
        b'6' => [14, 16, 16, 30, 17, 17, 14],
        b'7' => [31, 1, 2, 4, 8, 8, 8],
        b'8' => [14, 17, 17, 14, 17, 17, 14],
        b'9' => [14, 17, 17, 15, 1, 1, 14],
        b'-' => [0, 0, 0, 31, 0, 0, 0],
        b'+' => [0, 4, 4, 31, 4, 4, 0],
        b'/' => [1, 1, 2, 4, 8, 16, 16],
        b'.' => [0, 0, 0, 0, 0, 12, 12],
        b':' => [0, 12, 12, 0, 12, 12, 0],
        b'%' => [17, 2, 4, 8, 16, 17, 0],
        b'?' => [14, 17, 1, 2, 4, 0, 4],
        b'*' => [0, 21, 14, 31, 14, 21, 0],
        _ => return None,
    };
    Some(rows)
}

pub fn startup_fonts() -> Result<FontSet, TextError> {
    const GLYPH_COUNT: usize = 512;
    const CELL_W: u16 = 12;
    const CELL_H: u16 = 12;

    let mut offsets = [0u32; GLYPH_COUNT];
    let mut payload = vec![0u8];

    for code in 37u8..=122 {
        let Some(rows) = glyph_rows(code) else {
            continue;
        };
        offsets[code as usize] = payload.len() as u32;
        for y in 0..CELL_H as usize {
            let row = rows[y * 7 / CELL_H as usize];
            for x in 0..CELL_W as usize {
                let ink = x < 10 && ((row >> (4 - x / 2)) & 1) != 0;
                payload.push(if ink { 0xF1 } else { 0x01 });
            }
        }
    }

    let mut bytes = Vec::with_capacity(16 + GLYPH_COUNT * 4 + payload.len());
    bytes.extend_from_slice(b"ASF\0");
    bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&(GLYPH_COUNT as u32).to_le_bytes());
    bytes.extend_from_slice(&CELL_W.to_le_bytes());
    bytes.extend_from_slice(&CELL_H.to_le_bytes());
    for offset in offsets {
        bytes.extend_from_slice(&offset.to_le_bytes());
    }
    bytes.extend_from_slice(&payload);

    let font = AsfFont::parse(&bytes, AsfAlphaMode::Binarize)?;
    Ok(FontSet::from_fonts(vec![font]))
}
