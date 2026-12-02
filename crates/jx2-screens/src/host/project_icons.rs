use jx2_item::{default_slot, ItemKey};
use jx2_render::spr::DecodedSprFrame;
use jx2_ui::{SpriteKey, SpriteSource};

use super::project_ui::ProjectUiAssets;

const ICON_SIZE: u16 = 12;

struct IconArt {
    path: &'static str,
    color: [u8; 3],
    pixels: [&'static [u8; ICON_SIZE as usize]; ICON_SIZE as usize],
}

impl IconArt {
    fn key(&self) -> SpriteKey {
        SpriteKey::from_path(self.path, 0)
    }

    fn frame(&self) -> DecodedSprFrame {
        let rgba = self
            .pixels
            .iter()
            .flat_map(|row| row.iter())
            .flat_map(|pixel| match pixel {
                b'@' => [230, 250, 248, 255],
                b'+' => [self.color[0], self.color[1], self.color[2], 255],
                b'#' => [27, 43, 61, 255],
                _ => [0, 0, 0, 0],
            })
            .collect();
        DecodedSprFrame {
            width: ICON_SIZE,
            height: ICON_SIZE,
            offset_x: 0,
            offset_y: 0,
            rgba,
        }
    }
}

const WEAPON: IconArt = IconArt {
    path: r"\project-ui\icons\weapon.spr",
    color: [110, 189, 224],
    pixels: [
        b"............",
        b".........@#.",
        b"........@@#.",
        b".......@+#..",
        b"......@+#...",
        b"...#.@+#....",
        b"...##+#.....",
        b"....+###....",
        b"...++..#....",
        b"..++........",
        b".##.........",
        b"............",
    ],
};
const EQUIPMENT: IconArt = IconArt {
    path: r"\project-ui\icons\equipment.spr",
    color: [105, 168, 214],
    pixels: [
        b"............",
        b"..##....##..",
        b".#@+#..#+@#.",
        b".#@@####@@#.",
        b".#++++++++#.",
        b"..#++@@++#..",
        b"..#++++++#..",
        b"..#++##++#..",
        b"..#++##++#..",
        b"..########..",
        b"............",
        b"............",
    ],
};
const SUPPLY: IconArt = IconArt {
    path: r"\project-ui\icons\supply.spr",
    color: [228, 171, 91],
    pixels: [
        b"............",
        b"............",
        b"....####....",
        b"....#@@#....",
        b"....#++#....",
        b"...#@+++#...",
        b"..#@+++++#..",
        b"..#++@@++#..",
        b"..#++++++#..",
        b"...######...",
        b"............",
        b"............",
    ],
};
const SKILL: IconArt = IconArt {
    path: r"\project-ui\icons\skill.spr",
    color: [98, 220, 199],
    pixels: [
        b"............",
        b".....##.....",
        b"....#@+#....",
        b"...#@@++#...",
        b"..#@@++++#..",
        b".#@@+##+++#.",
        b".#@++##+++#.",
        b"..#++++++#..",
        b"...#++++#...",
        b"....#++#....",
        b".....##.....",
        b"............",
    ],
};
const MOVEMENT: IconArt = IconArt {
    path: r"\project-ui\icons\movement.spr",
    color: [154, 165, 249],
    pixels: [
        b"............",
        b"....#.......",
        b"....@#......",
        b"..#..@#.....",
        b"..@#..@#....",
        b"...@#..@#...",
        b"...+#..+#...",
        b"..+#..+#....",
        b"..#..+#.....",
        b"....+#......",
        b"....#.......",
        b"............",
    ],
};

pub(super) struct ProjectSprites<'a>(pub(super) Option<&'a ProjectUiAssets>);

impl ProjectSprites<'_> {
    pub(super) fn item_icon(&self, item: ItemKey) -> SpriteKey {
        let fallback = match default_slot(item) {
            Some(slot) if slot.index() == 2 => &WEAPON,
            Some(_) => &EQUIPMENT,
            None => &SUPPLY,
        };
        self.override_key(|| {
            format!(
                r"\project-ui\items\{}-{}-{}.spr",
                item.genre, item.detail, item.particular
            )
        })
        .unwrap_or_else(|| fallback.key())
    }

    pub(super) fn skill_icon(&self, id: u16, movement: bool) -> SpriteKey {
        self.override_key(|| format!(r"\project-ui\skills\{id}.spr"))
            .unwrap_or_else(|| {
                if movement {
                    MOVEMENT.key()
                } else {
                    SKILL.key()
                }
            })
    }

    pub(super) fn quickbar_slot(&self) -> Option<SpriteKey> {
        self.override_key(|| r"\project-ui\quickbar-slot.spr")
    }

    fn override_key<P: AsRef<str>>(&self, path: impl FnOnce() -> P) -> Option<SpriteKey> {
        let assets = self.0?;
        let key = SpriteKey::from_path(path().as_ref(), 0);
        assets.sprites().has_frame(key).then_some(key)
    }
}

fn built_in(key: SpriteKey) -> Option<&'static IconArt> {
    [&WEAPON, &EQUIPMENT, &SUPPLY, &SKILL, &MOVEMENT]
        .into_iter()
        .find(|art| art.key() == key)
}

impl SpriteSource for ProjectSprites<'_> {
    fn frame(&mut self, key: SpriteKey) -> Option<DecodedSprFrame> {
        self.0
            .and_then(|assets| assets.sprites().frame(key))
            .or_else(|| built_in(key).map(IconArt::frame))
    }

    fn contains(&self, hash: u32) -> bool {
        built_in(SpriteKey::new(hash, 0)).is_some()
            || self.0.is_some_and(|assets| assets.sprites().contains(hash))
    }
}
