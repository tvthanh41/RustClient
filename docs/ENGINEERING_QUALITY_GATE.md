# Cổng Chất Lượng Kỹ Thuật (ENGINEERING QUALITY GATE)

> **Trạng thái:** BẮT BUỘC — áp dụng cho **mọi** task, mọi feature, mọi agent.
> **Ban hành:** `2026-11-08` sau sự cố FEAT-10 (xem §1).
> **Được nhắc tới từ:** [`AGENTS.md`](../AGENTS.md), [`GEMINI.md`](../GEMINI.md), [`docs/tasks/TASK_TEMPLATE.md`](tasks/TASK_TEMPLATE.md).

---

## 1. Vì sao tài liệu này tồn tại (sự cố thật, không phải lý thuyết)

`FEAT-10` (DawnUI) được merge với tuyên bố **"10/10 task ✅"**, `cargo test` **315 test xanh, 0 failed**,
`clippy -D warnings` sạch. Ngay sau đó `Task-10-11` phát hiện **8 lỗi thật**, gồm 4 lỗi mức
Critical/High khiến người dùng không dùng được tính năng.

Truy nguyên ra **4 cơ chế sinh lỗi lặp lại** (không phải "code ẩu từng dòng"):

| # | Cơ chế | Biểu hiện trong FEAT-10 |
| :--- | :--- | :--- |
| **A** | **Capability mồ côi** — tính năng hoàn chỉnh + có test, nhưng **không có caller** ở tầng lắp ráp cuối | `UiTree::dispatch` (kéo cửa sổ), `ButtonInteraction::tick` (giữ chuột), `append_edit_overlay` (caret), `TooltipManager::visible` (hộp tip), `UiQuad::stretch` (co giãn), `AtlasEntry` offset |
| **B** | **Hai nguồn sự thật** — cùng một sự thật lưu 2 nơi, đồng bộ tay ⇒ lệch | `screens: Vec<OpenScreen>` **và** `ScreenStack`; `UiTree` **và** `ButtonInteraction` cùng giữ pressed/hover |
| **C** | **Vá tại điểm phát hiện, không quét bất biến** | Lỗi trùng `WidgetId(0,0)` đã biết, đã tạo `ScreenId`, nhưng chỉ sửa 1/3 call site; `remove_root(WidgetId)` còn nguyên |
| **D** | **Test tự chứng minh / test khoá bug** — test viết **từ code** chứ không từ spec | `screens().len()` giảm là "đúng"; `assert!(tree.pressed().is_none())` luôn đúng vì `dispatch` không bao giờ được gọi; `assert_eq!(clip, absolute)` khoá chính hành vi sai |

**Kết luận cốt lõi:** *test xanh không chứng minh tính năng chạy*. Test chỉ chứng minh
"những gì tôi nghĩ để kiểm tra thì vẫn đúng". Vì vậy cần **cổng kiểm tra bắt buộc** dưới đây.

---

## 2. Definition of Done — 5 câu hỏi bắt buộc trả lời trước khi đánh dấu `[x]`

Mọi task, trước khi tick AC và commit, **phải trả lời bằng chứng cụ thể** (ghi vào mục
"DoD Evidence" của file task, không chỉ nói "đã làm"):

1. **Ai gọi API này trong production?**
   - Kể tên **đường đi thật**: `main → A::f → B::g`. Nếu chỉ test/example gọi ⇒ đó là
     **capability mồ côi**, chưa xong.
   - Lệnh kiểm: `rg "tên_hàm\(" crates/<crate>/src` và `rg "tên_hàm\(" crates/*/examples crates/*/tests`.
2. **Có test ở đúng tầng lắp ráp chưa?**
   - Bug nằm ở **đường nối** thì test phải ở **đường nối**. Test tầng thấp chỉ chứng minh
     mảnh rời đúng, không chứng minh hệ thống đúng.
   - Quy ước tầng: `unit` (trong `src`, hàm thuần) → `integration` (`tests/`, dùng API public
     như production) → `end-to-end` (example/demo có artifact quan sát được).
3. **Test assert giá trị quan sát được hay assert lại code?**
   - ✅ Tốt: "màn hình còn lại là `[A, B]`", "cửa sổ dời `(30, 15)`", "vertex chữ màu `255,255,0`",
     "draw list có chữ *Gợi ý thật*".
   - ❌ Xấu: `assert!(x.is_none())` khi `x` chưa bao giờ được set; `assert_eq!(len(), n)` mà
     hành vi sai cũng cho `n`; `assert_eq!(kết_quả, chính_giá_trị_vừa_tính)`.
4. **Có trường/field/state nào được set mà không được đọc (hoặc ngược lại)?**
   - Mọi `pub` field mới phải có **consumer** ngay trong task này. Nếu chưa có, **đừng thêm**;
     nếu cần "để sau" thì phải có `todo!()`/`unimplemented!()` + task con có mã, để lỗi nổ sớm.
   - Rust **không** cảnh báo field `pub` bị bỏ quên (`dead_code` chỉ bắt item private).
5. **Doc comment và thân hàm có khớp?**
   - Comment hứa "(kèm lớp phủ ô nhập)" thì thân hàm **phải** gọi `append_edit_overlay`.
   - Comment viết lúc đọc spec, code viết lúc ráp ⇒ hai thứ lệch nhau. Đọc lại comment sau khi code.

---

## 3. Quy tắc "quét bất biến" (Fix một lỗi ⇒ grep toàn bộ)

Khi phát hiện một lỗi thuộc loại **sai khoá/định danh**, **sai nguồn sự thật**, **thiếu nối dây**:

1. Viết ra **bất biến** bị vi phạm, bằng một câu (ví dụ: *"màn hình chỉ được so sánh bằng
   `ScreenId`"*).
2. `rg` **toàn bộ** chỗ có thể vi phạm bất biến đó (không chỉ file đang sửa).
3. Sửa **hết**, hoặc ghi rõ lý do từng chỗ được miễn.
4. Nếu bất biến quan trọng: thêm **test bảo vệ bất biến** + comment `// BẤT BIẾN:` tại chỗ khai báo.

Ví dụ đã bỏ sót ở FEAT-10: lỗi so sánh màn hình bằng `WidgetId` được sửa trong `ScreenStack`,
nhưng còn 2 chỗ trong `shell/mod.rs` + `remove_root()` vẫn dùng `WidgetId`.

---

## 4. Quy tắc "một nguồn sự thật" (chống cơ chế B)

- Cùng một dữ kiện **không** được lưu ở 2 nơi rồi đồng bộ tay. Chọn **một** nơi sở hữu, nơi
  khác **suy ra** (hàm/iterator) hoặc **bỏ hẳn**.
- Trạng thái gắn với `WidgetId` **phải** sống cùng cây widget chứa nó (`WidgetId` chỉ duy nhất
  trong một cây).
- Khi spec đề xuất cấu trúc A mà code cài thành A + B song song ⇒ **dừng lại**, đó là mầm bug.

---

## 5. Ba dạng test giả (cấm dùng) và cách thay thế

| Dạng giả | Dấu hiệu | Thay bằng |
| :--- | :--- | :--- |
| **Vacuous** | Assert một giá trị mà code chưa bao giờ set (feature chưa nối) | Test phải chứng minh **cả hai chiều**: có tác dụng khi đúng điều kiện, không tác dụng khi bị chặn |
| **Self-referential** | Assert lên chính object vừa tạo/giá trị vừa pop | Assert lên **hệ quả quan sát được** sau thao tác (trạng thái còn lại, pixel, vị trí, danh sách) |
| **Bug-locking** | Assert đúng hành vi hiện tại dù spec nói khác | Viết test **từ spec/AC**, không từ code; nếu phải đổi hành vi thì sửa test kèm lý do trong bug log |

Quy tắc vàng: **test phải đỏ khi bug quay lại.** Nếu không mô tả được "bug gì sẽ làm test này đỏ"
⇒ test đó vô nghĩa.

---

## 6. Bảng nối dây bắt buộc trong mỗi task (chống cơ chế A)

Với **mỗi** API/cờ/field mới, task phải có bảng:

| API / Field | Ai gọi trong production | Test ở tầng lắp ráp | Ghi chú |
| :--- | :--- | :--- | :--- |
| `UiTree::dispatch` | `DawnUiShell::handle_with` | `window_drag_in_shell_...` | nếu ô này trống ⇒ chưa xong |

Không chấp nhận ô "Ai gọi" để trống, trừ khi API là **thư viện công khai có chủ đích**
(ghi rõ "public API cho FEAT-XX").

---

## 7. Nợ kỹ thuật phải tồn tại **bằng mã**, không bằng văn xuôi

- Cấm: "chỉ vẽ màn hình trên cùng — đủ cho demo" ghi trong báo cáo rồi vẫn tick AC `[x]`.
- Bắt buộc: `// TODO(FEAT-XX-YY): ...` tại đúng chỗ, **và** một task con trong `INDEX.md`,
  **và** AC của task hiện tại ghi rõ "phần X hoãn sang Task-YY" (không được tick AC bao trùm).

---

## 8. Định nghĩa "XONG" (áp dụng thay cho "test xanh")

Một task chỉ được coi là xong khi **tất cả** đúng:

- [ ] `cargo clippy -p <crate> --all-targets -- -D warnings` sạch; `cargo fmt -p <crate> -- --check` sạch **cho crate thuộc phạm vi**. (`cargo fmt --all` còn drift ở crate khác thì xử lý bằng **một commit format riêng**, không trộn vào commit fix.)
- [ ] `cargo test --workspace` 100% pass.
- [ ] 5 câu hỏi DoD (§2) đã trả lời kèm bằng chứng trong file task.
- [ ] Bảng nối dây (§6) không còn ô trống.
- [ ] Mỗi AC có **tên test cụ thể** chứng minh (không chỉ "đã kiểm tra").
- [ ] Artifact end-to-end (ảnh/log/số đo) được tạo lại và **so sánh với kỳ vọng** — không chỉ
      "chạy không crash".
- [ ] Không còn `TODO`/`todo!()`/`unimplemented!()` chưa có task đích.

---

## 9. Checklist review dành cho người review (dùng khi audit một PR)

1. `rg "pub fn" <file mới>` — từng hàm: ai gọi? (nếu chỉ test ⇒ hỏi lại)
2. `rg "\.([a-z_]+)" ` trên field mới — field có được đọc ở đâu không?
3. Diff test: có assertion nào **sẽ vẫn xanh** nếu xoá phần implementation vừa thêm? (nếu có ⇒ test giả)
4. Diff có 2 cấu trúc lưu cùng dữ kiện không? (⇒ cơ chế B)
5. Comment/doc có hứa điều code không làm không? (⇒ bug #5a)
6. AC nào không có tên test đi kèm? (⇒ AC trên giấy)
7. Có thay đổi hành vi nào **không** có test nhắc tới không? (⇒ hành vi may rủi)

---

## 10. Cơ chế sinh lỗi thứ 5 — "Vá đúng nhưng sai **đường nối**" (bài học Task-10-12)

> **Sự cố thật (2026-11-08):** `Task-10-11` đã tick 10/10 AC, xanh 315 test. Audit hậu kiểm vẫn tìm
> thêm **7 lỗi** (2 HIGH) — và cả 7 đều nằm ở một **đường nối (seam)** mà test cũ không bắc qua.

| Seam bị bỏ qua | Lỗi | Vì sao test cũ không thấy |
| :--- | :--- | :--- |
| **Geometry trên GPU ↔ trên CPU** | B1: 56 nút vẽ được nhưng không bấm được | Test chỉ assert `quad.destination` (đầu ra GPU), không assert `widget.absolute`/`hit_test` |
| **Bảng phân loại A ↔ bảng B** | B2a/B7a: `Jigsaw2` bị coi là control | Hai bảng **giống nhau** nên không có triệu chứng — đến khi cần đổi một lớp thì đổi không tới |
| **`hit_test` ↔ `hit_test_interactive`** | B2b: bấm nút lại kéo cửa sổ | Fixture không có ảnh trang trí phủ **lên** nút |
| **Giả định cũ ↔ tính năng mới** | B3: dedupe theo `(hash, modal)` phá bất biến "modal là hậu tố" | Không có test bất biến cho `[A,B,M1,M2]` |
| **Bản copy 1 ↔ bản copy 2 của cùng idiom** | B4: `cancel_drag_and_capture` lặp lại lỗi thứ tự vừa sửa ở `FocusLost` | Test chỉ phủ nhánh `FocusLost`, không phủ `Esc` |
| **Đường có sự kiện ↔ đường không sự kiện** | B5: `close`/`Esc` không làm mới con trỏ | Cursor chỉ được tính trong `handle(point: Some)` |
| **Comment ↔ thân hàm** | B6: doc hứa đo bằng `metrics`, code dùng ước lượng | Không ai đọc lại comment sau khi code |
| **Trạng thái cây ↔ trạng thái máy nút** | B7b: nút sáng `Hover` nhưng `ButtonInteraction` không biết | Test hover chạy khi **không** có edit focus |
| **Widget đơn ↔ widget anh em** | B7c: nút thumb là **anh em** của scrollbar, không phải con | Fixture tự dựng thanh cuộn "sạch" theo mô hình trong đầu |

**Quy tắc mới (bắt buộc):**

8. **Liệt kê seam trước khi sửa.** Với mỗi hành vi, viết ra: "sự thật này còn được tính ở đâu nữa?"
   (geometry CPU/GPU, hit-test thường/tương tác, bảng lớp, con trỏ, tooltip, scroll, focus).
   Không có câu trả lời ⇒ chưa hiểu hệ thống.
9. **Test bất biến trên dữ liệu thật, không chỉ fixture tay.** Một test quét **toàn bộ** `ui.pak`
   (221 layout) bắt được các hình dạng dữ liệu mà fixture tự dựng không bao giờ có:
   `Width=0`, `Jigsaw2`, `_Btn` là anh em, `$Tip` ngoài họ button, thanh cuộn `300×0`.
   Mẫu: [`crates/jx2-ui/tests/parity_invariants_tests.rs`](../crates/jx2-ui/tests/parity_invariants_tests.rs).
10. **Khi phát hiện lỗi "cùng loại nhưng khác chỗ", dừng lại và gom về một hàm** (`release_pressed`,
    `refresh_cursor`, `resolve_thumb_button`). Sửa bản copy là mời bug quay lại.
11. **Không được "sửa test cho xanh" bằng cách nới assertion** — nếu spec nói `Normal` mà thực tế
    đúng là `Hover`, sửa **AC kèm lý do**, ghi vào bug log (xem `Task-10-12.md` §6, dòng B4).
12. **Phát hiện ngoài phạm vi ⇒ ghi nợ có mã, không im lặng.** `Task-10-12` phát hiện B8 (engine
    `Dock` chưa `Measure`) nhưng **không** sửa vội; đã ghi `// TODO(FEAT-10-13)` + dòng task trong
    `INDEX.md` + §8 của task doc + test canh chừng in ra số liệu liên quan.
