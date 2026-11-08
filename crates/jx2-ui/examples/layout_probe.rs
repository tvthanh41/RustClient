//! Công cụ dò nhanh `data\ui.pak`: đếm entry, layout, section, cảnh báo.
//!
//! ```powershell
//! cargo run -p jx2-ui --example layout_probe -- "D:\Games\Volam\Client-2021-Offline-Original\data\ui.pak"
//! ```

use std::collections::BTreeMap;
use std::env;
use std::path::Path;

use jx2_ui::LayoutWarning;
use jx2_vfs::PakArchive;

fn warning_kind(warning: &LayoutWarning) -> &'static str {
    match warning {
        LayoutWarning::EmptyType { .. } => "EmptyType",
        LayoutWarning::MalformedType { .. } => "MalformedType",
        LayoutWarning::UnknownType { .. } => "UnknownType",
        LayoutWarning::ParentNotFound { .. } => "ParentNotFound",
        LayoutWarning::ParentCycle { .. } => "ParentCycle",
        LayoutWarning::PrototypeNotFound { .. } => "PrototypeNotFound",
        LayoutWarning::PrototypeCycle { .. } => "PrototypeCycle",
        LayoutWarning::DuplicateSection { .. } => "DuplicateSection",
        LayoutWarning::EmptySectionName { .. } => "EmptySectionName",
        LayoutWarning::EmptyKey { .. } => "EmptyKey",
        LayoutWarning::InvalidValue { .. } => "InvalidValue",
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let default = r"D:\Games\Volam\Client-2021-Offline-Original\data\ui.pak";
    let path = env::args().nth(1).unwrap_or_else(|| default.to_string());
    if !Path::new(&path).exists() {
        eprintln!("không thấy {path}");
        return Ok(());
    }

    let pak = PakArchive::open(&path)?;
    let layouts = jx2_ui::load_all_layouts_from_pak(&pak);
    let stats = jx2_ui::summarize(&layouts);

    let mut classes: BTreeMap<&str, usize> = BTreeMap::new();
    let mut warnings: BTreeMap<&str, usize> = BTreeMap::new();
    for doc in &layouts {
        for section in &doc.sections {
            *classes.entry(section.class.name()).or_default() += 1;
        }
        for warning in &doc.warnings {
            *warnings.entry(warning_kind(warning)).or_default() += 1;
        }
    }

    println!("tệp: {path}");
    println!("entry: {}", pak.entries().len());
    println!("thống kê: {stats:?}");
    println!("lớp điều khiển:");
    for (name, count) in &classes {
        println!("  {name:<24} {count}");
    }
    println!("cảnh báo:");
    for (kind, count) in &warnings {
        println!("  {kind:<22} {count}");
    }
    Ok(())
}
