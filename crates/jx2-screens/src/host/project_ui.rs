use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::io;
use std::path::Path;
use std::rc::Rc;

use jx2_ui::render::UiSpriteAtlas;
use jx2_ui::{parse_layout, DawnUiShell, DrawList, LayoutDoc, PakSpriteSource};
use jx2_vfs::{PakArchive, VfsError};

pub(super) struct ProjectUiAssets {
    layouts: HashMap<u32, LayoutDoc>,
    sprites: Rc<RefCell<PakSpriteSource>>,
}

impl ProjectUiAssets {
    pub(super) fn load(
        directory: &Path,
        layout_hashes: impl IntoIterator<Item = u32>,
    ) -> io::Result<Option<Self>> {
        let mut archives = Vec::new();
        for name in ["screen-ui-patch.pak", "screen-ui.pak"] {
            let path = directory.join(name);
            match PakArchive::open(&path) {
                Ok(archive) => archives.push((name, archive)),
                Err(VfsError::Io(err)) if err.kind() == io::ErrorKind::NotFound => {}
                Err(err) => return Err(io::Error::other(format!("{}: {err}", path.display()))),
            }
        }
        if archives.is_empty() {
            return Ok(None);
        }

        let mut layouts = HashMap::new();
        for hash in layout_hashes.into_iter().collect::<BTreeSet<_>>() {
            let Some((name, archive)) = archives
                .iter()
                .find(|(_, archive)| archive.contains_hash(hash))
            else {
                continue;
            };
            let bytes = archive.read_file_by_hash(hash).map_err(|err| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("{name} layout 0x{hash:08x}: {err}"),
                )
            })?;
            let doc = parse_layout(&bytes, hash);
            if doc.root.is_none() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("{name} layout 0x{hash:08x} has no root widget"),
                ));
            }
            layouts.insert(hash, doc);
        }

        Ok(Some(Self {
            layouts,
            sprites: Rc::new(RefCell::new(PakSpriteSource::from_archives(archives))),
        }))
    }

    pub(super) fn apply_layouts(&self, layouts: &mut [LayoutDoc]) {
        for doc in layouts {
            if let Some(replacement) = self.layouts.get(&doc.hash) {
                *doc = replacement.clone();
            }
        }
    }

    pub(super) fn set_sprite_dimensions(&self, shell: &mut DawnUiShell) {
        shell.set_sprite_dimensions(Box::new(Rc::clone(&self.sprites)));
    }

    pub(super) fn fill_atlas(&self, atlas: &mut UiSpriteAtlas, draw_list: &DrawList) -> bool {
        atlas.fill_from(&mut *self.sprites.borrow_mut(), &draw_list.sprite_keys()) > 0
    }
}
