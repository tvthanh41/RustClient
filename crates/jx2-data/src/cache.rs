use std::collections::HashMap;
use std::sync::Arc;
use parking_lot::RwLock;
use jx2_vfs::Vfs;
use crate::error::DataError;
use crate::loader::load_tab_from_vfs;
use crate::tab::TabDocument;

/// Bộ đệm lưu trữ các bảng dữ liệu tĩnh trong RAM, hỗ trợ truy cập đồng thời đa luồng an toàn
#[derive(Debug, Default)]
pub struct TableCache {
    cache: RwLock<HashMap<String, Arc<TabDocument>>>,
}

impl TableCache {
    /// Khởi tạo một bộ đệm bảng dữ liệu mới
    pub fn new() -> Self {
        Self {
            cache: RwLock::new(HashMap::new()),
        }
    }

    /// Lấy bảng dữ liệu từ bộ đệm. Nếu chưa nạp, tự động đọc từ VFS, phân tích và lưu vào cache.
    pub fn get_or_load(&self, vfs: &Vfs, path: &str) -> Result<Arc<TabDocument>, DataError> {
        let key = path.replace('/', "\\").to_ascii_lowercase();

        // 1. Kiểm tra nhanh qua Read Lock (Fast Path)
        {
            let read_guard = self.cache.read();
            if let Some(doc) = read_guard.get(&key) {
                return Ok(doc.clone());
            }
        }

        // 2. Nạp từ VFS nếu chưa có trong Cache (Slow Path)
        let doc = load_tab_from_vfs(vfs, path)?;
        let arc_doc = Arc::new(doc);

        // 3. Ghi vào Cache qua Write Lock (kiểm tra lại phòng trường hợp thread khác vừa nạp)
        let mut write_guard = self.cache.write();
        if let Some(existing) = write_guard.get(&key) {
            return Ok(existing.clone());
        }

        write_guard.insert(key, arc_doc.clone());
        Ok(arc_doc)
    }

    /// Nạp trước (Preload) một danh sách các bảng dữ liệu vào bộ đệm
    pub fn preload(&self, vfs: &Vfs, paths: &[&str]) -> Result<(), DataError> {
        for &path in paths {
            self.get_or_load(vfs, path)?;
        }
        Ok(())
    }

    /// Kiểm tra xem một bảng dữ liệu đã được cache hay chưa
    pub fn contains(&self, path: &str) -> bool {
        let key = path.replace('/', "\\").to_ascii_lowercase();
        self.cache.read().contains_key(&key)
    }

    /// Số lượng bảng dữ liệu đang được lưu trữ trong bộ đệm
    pub fn len(&self) -> usize {
        self.cache.read().len()
    }

    /// Kiểm tra xem bộ đệm có rỗng hay không
    pub fn is_empty(&self) -> bool {
        self.cache.read().is_empty()
    }

    /// Xóa toàn bộ dữ liệu trong bộ đệm
    pub fn clear(&self) {
        self.cache.write().clear();
    }
}

