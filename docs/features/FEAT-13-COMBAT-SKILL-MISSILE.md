# FEAT-13: Hệ Thống Chiến Đấu, Kỹ Năng Võ Công & Đạn Đạo (Missile)
## Martial Arts Skill Trees, Projectile Trajectory Engine & Combat Visual Feedback

The [FEAT-13 task index](../tasks/FEAT-13/INDEX.md) links the implementation plan, verified evidence and acceptance checks.

> **Metadata:**
> - **Mã tính năng:** `FEAT-13`
> - **Mức độ ưu tiên:** `P1 (Core Gameplay - Cốt lõi trải nghiệm)`
> - **Độ phức tạp:** `9/10`
> - **Tổng số session ước tính:** `7 sessions (~35 giờ)`
> - **Module gốc Kingsoft:** `z.exe` (`KSkill`, `KMissle`, `settings/skill.txt`, `settings/missle.txt`)
> - **Crate đích trong Rust:** `crates/jx2-combat`

---

## 1. Tổng Quan Cấp Cao (High-Level Overview)

Võ học kiếm hiệp là linh hồn cốt lõi của dòng game Võ Lâm Truyền Kỳ 2. Hệ thống kỹ năng và chiến đấu bao gồm một chuỗi các cơ chế phối hợp chặt chẽ:

1. **Cây Kỹ Năng Môn Phái & Dữ Liệu Võ Công (`settings/skill.txt`):**
   - Thập đại môn phái với các nhánh võ học đặc sắc: Thiếu Lâm (Quyền, Trượng, Đao), Võ Đang (Đạo gia, Tục gia), Nga Mi (Phật gia, Tục gia), Đường Môn, Cái Bang, v.v.
   - Mỗi chiêu thức có: Cấp độ chiêu thức (1..20+), yêu cầu vũ khí, tiêu hao Nội lực (Mana), Thể lực, thời gian hồi chiêu (Cooldown), cự ly thi triển (Cast Range), loại mục tiêu (Tự thân, Đồng minh, Kẻ địch, Điểm trên mặt đất).
2. **Quy Trình Thi Triển Kỹ Năng (Skill Casting Pipeline):**
   - **Giai đoạn Vận công (Charge / Wind-up):** Nhân vật bắt đầu thế đứng niệm chú hoặc tụ khí, xuất hiện vòng hào quang dưới chân. Nếu bị đánh giật lùi có thể bị ngắt chiêu.
   - **Giai đoạn Xuất chiêu (Cast Execution):** Kích hoạt hoạt ảnh vung kiếm/tung chưởng, phát âm thanh ra chiêu, gửi gói tin `c2s_castskill` lên server, bắt đầu tính thời gian hồi chiêu (Cooldown Timer).
   - **Giai đoạn Hồi phục (Recovery / Backswing):** Thời gian thu thế trước khi có thể thực hiện hành động tiếp theo.
3. **Hệ Thống Đạn Đạo & Tia Phép Thuật (`KMissle`):**
   - Hầu hết các chiêu thức đánh xa (như phi đao Đường Môn, kiếm khí Võ Đang, chưởng rồng Cái Bang) đều sinh ra một thực thể đạn đạo mang tên `KMissle`:
     - Quỹ đạo bay (Trajectory): Bay thẳng, bay hình vòng cung, bay đuổi theo mục tiêu (Homing), bay xoay tròn hoặc cắm cọc tại chỗ (AoE trap).
     - Kiểm tra va chạm (Collision Detection): Đạn đạo bay trên lưới, kiểm tra va chạm với vật cản hoặc cơ thể đối phương.
     - Vòng đời: Khi chạm mục tiêu hoặc hết tầm bay, đạn đạo phát nổ thành hoạt ảnh va chạm (Hit VFX) và tự hủy.
4. **Hiệu Ứng Sát Thương Nổi (Floating Combat Text) & Trạng Thái Ngũ Hành:**
   - Số sát thương nhảy lên trên đầu mục tiêu: Sát thương thường (Trắng), Sát thương chí mạng (Vàng kim phóng to), Né tránh (Chữ "Né" màu xanh), Kháng đòn.
   - Các hiệu ứng trạng thái bất lợi: Trúng độc (mất máu theo thời gian, người chuyển màu xanh lá), Làm chậm (người đóng băng màu xanh dương), Choáng (vòng sao quay trên đầu), Bỏng lửa (cháy rực).
5. **Thanh Phím Tắt Xuất Chiêu (QuickSlot Bar):**
   - Gán kỹ năng vào Chuột Trái, Chuột Phải, các phím nóng `1`–`8` và `F1`–`F8`.

---

## 2. Đánh Giá Mức Độ Quan Trọng & Chiến Lược Đa Nền Tảng

- **Mức độ quan trọng: P1 (Cốt lõi).** Nếu không có phân hệ chiến đấu, người chơi chỉ có thể chạy qua lại trên bản đồ mà không thể đánh quái, luyện cấp hay tham gia chiến trường Tống Kim.
- **Chiến lược hiện đại hóa bằng Rust:**
  - Logic đạn đạo và kiểm tra va chạm của Kingsoft trong `KMissle` cũ chạy bằng các vòng lặp đơn luồng, dễ bị tụt khung hình khi trong trận đánh có hàng trăm tia kiếm khí bay cùng lúc.
  - Crate `jx2-combat` thiết kế hệ thống đạn đạo dạng ECS (Entity Component System) nhẹ và bộ đệm hạt bay (SOA - Structure of Arrays) tối ưu cho SIMD của CPU:
    - Xử lý đồng thời 2,000 viên đạn bay trên màn hình mà không tốn quá 1 ms CPU.
    - Dự đoán đạn bay phía client mượt mà, đồng thời tiếp nhận gói tin sát thương chính thức từ server.

---

## 3. Danh Sách Tính Năng Nhỏ (Sub-Features Breakdown)

1. **SUB-13.1: Bộ Nạp Dữ Liệu Kỹ Năng & Đạn Đạo (`SkillDatabase & MissleDatabase`)**
   - Nạp và phân tích `settings/skill.txt` và `settings/missle.txt`.
   - Lưu trữ thông số theo cấp độ kỹ năng: Sát thương cơ bản, nội lực tiêu hao, tầm đánh, thời gian hồi chiêu.
2. **SUB-13.2: Bộ Quản Lý Kỹ Năng Nhân Vật & Hồi Chiêu (`SkillManager & Cooldown`)**
   - Quản lý danh sách võ công đã học và cấp độ hiện tại của nhân vật.
   - Đồng hồ đếm ngược thời gian hồi chiêu (Cooldown Watcher) và vẽ lớp phủ tối xoay vòng trên icon kỹ năng UI.
3. **SUB-13.3: Hệ Thống Đạn Đạo Khối Lượng Lớn (`MissileEngine`)**
   - Khởi tạo viên đạn mang hướng bay, vận tốc, tầm bay tối đa và thực thể mục tiêu.
   - Cập nhật tọa độ đạn bay mỗi nhịp tick và kiểm tra va chạm với quái/người chơi.
4. **SUB-13.4: Hiệu Ứng Chữ Sát Thương Nổi & Trạng Thái Ngũ Hành (Floating Combat Text & Buffs)**
   - Tạo chữ số sát thương bay lên trên đầu và mờ dần (Alpha Fade out) trong 1 giây.
   - Áp dụng các shader đổi màu cơ thể khi bị trúng độc, đóng băng hoặc thiêu đốt.
5. **SUB-13.5: Bộ Điều Phối Phím Tắt Võ Công (Combat Input Controller)**
   - Bắt click chuột trái/phải lên mục tiêu để tự động vào tầm đánh và tung chiêu.
   - Chuyển đổi nhanh chiêu thức gán trên các phím nóng `1`–`8`.

---

## 4. Kế Hoạch Phân Rã Nhiệm Vụ 5 Tiếng (Session Task Decomposition)

### TASK-13-01: Phân tích và nạp cơ sở dữ liệu settings/skill.txt & missle.txt
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Tạo crate `jx2-combat`, đọc toàn bộ các cột thông số trong `settings/skill.txt` và `settings/missle.txt` thông qua `jx2-data`.
- **Tài liệu tham chiếu:** File `settings/skill.txt` trích xuất trong `Jx2_2017_Research`.
- **Đầu vào:** File text cấu hình kỹ năng.
- **Đầu ra:** File `crates/jx2-combat/src/data/skill_def.rs`, `crates/jx2-combat/src/data/missle_def.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Nạp thành công hơn 1,000 chiêu thức võ công của toàn bộ các môn phái.
  - [ ] Tra cứu chiêu thức theo ID và tính đúng thông số theo cấp độ chiêu thức.
  - [ ] Unit test nạp toàn bộ bảng không lỗi.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-combat --test skill_data_tests
  ```

---

### TASK-13-02: Cài đặt Bộ Quản lý Hồi chiêu (Cooldown Engine) & Kiểm tra Điều kiện Ra đòn
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Xây dựng logic kiểm tra điều kiện xuất chiêu (đủ mana, đủ cự ly, vũ khí phù hợp) và bộ đếm hồi chiêu.
- **Tài liệu tham chiếu:** Hàm `KSkill::CanCast` trong `z.exe`.
- **Đầu vào:** Trạng thái nhân vật hiện tại và ID chiêu thức muốn dùng.
- **Đầu ra:** File `crates/jx2-combat/src/cooldown.rs`, `crates/jx2-combat/src/validator.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Ngăn chặn ra đòn khi chiêu thức đang trong thời gian hồi chiêu.
  - [ ] Trả về tỷ lệ phần trăm hồi chiêu còn lại `cooldown_progress` từ `0.0` đến `1.0` để vẽ quạt tối trên giao diện.
  - [ ] Unit test mô phỏng chuỗi combo 3 chiêu liên tiếp.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-combat --test cooldown_tests
  ```

---

### TASK-13-03: Cài đặt Hệ thống Đạn đạo MissileEngine hiệu năng cao
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Xây dựng struct `MissileManager` quản lý mảng đạn đạo, cập nhật vị trí theo các dạng quỹ đạo (Thẳng, Đuổi mục tiêu, Vòng cung).
- **Tài liệu tham chiếu:** Lớp `KMissle` trong `z.exe`.
- **Đầu vào:** Thông số đạn đạo từ `missle_def`.
- **Đầu ra:** File `crates/jx2-combat/src/missile/engine.rs`, `crates/jx2-combat/src/missile/trajectory.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Đạn bay theo đúng hướng và tốc độ quy định.
  - [ ] Đạn đuổi mục tiêu tự động uốn cong quỹ đạo bám sát theo vị trí kẻ địch đang di chuyển.
  - [ ] Xóa đạn khi va chạm hoặc bay hết tầm tối đa.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-combat --test missile_tests
  ```

---

### TASK-13-04: Xây dựng Hệ thống Chữ Sát Thương Nổi (Floating Combat Text)
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Kết nối với `jx2-render` để vẽ các con số sát thương nhảy lên trên đầu mục tiêu và mờ dần trong không gian 2.5D.
- **Tài liệu tham chiếu:** Font số sát thương trong `Spr.pak`.
- **Đầu vào:** Số lượng sát thương, loại sát thương (thường, chí mạng, độc, né).
- **Đầu ra:** File `crates/jx2-combat/src/feedback/floating_text.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Số sát thương nảy lên theo chuyển động parabol tự nhiên và biến mất sau 1 giây.
  - [ ] Phân biệt rõ ràng màu sắc: Vàng kim chí mạng to hơn số thường màu trắng.
  - [ ] Hiển thị chính xác ngay cả khi nhiều số sát thương nhảy cùng 1 lúc (tự động so le tránh đè nhau).
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-combat --example floating_text_demo
  ```

---

### TASK-13-05: Cài đặt Hệ thống Hiệu ứng Trạng thái Buff / Debuff Ngũ Hành
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Quản lý danh sách các trạng thái bất lợi hoặc có lợi trên người thực thể (Trúng độc, Đóng băng, Hộ thể kim quang).
- **Tài liệu tham chiếu:** Bảng trạng thái trong `settings/state.txt`.
- **Đầu vào:** Gói tin `s2c_stateeffect` từ server.
- **Đầu ra:** File `crates/jx2-combat/src/buff.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Đếm ngược thời gian duy trì của từng Buff/Debuff.
  - [ ] Tự động gỡ bỏ trạng thái khi hết thời gian hoặc khi chết.
  - [ ] Kích hoạt đúng shader đổi màu cơ thể trên tầng đồ họa.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-combat --test buff_tests
  ```

---

### TASK-13-06: Tích hợp Gói tin Chiến đấu từ Mạng (FEAT-05 $\rightarrow$ FEAT-13)
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Gửi gói tin `c2s_castskill` khi người chơi click chiêu thức và nhận gói tin `s2c_castskill`, `s2c_applydamage` để kích hoạt đạn đạo và sát thương.
- **Tài liệu tham chiếu:** Opcodes combat trong `jx2-protocol`.
- **Đầu vào:** Thao tác chuột của người chơi.
- **Đầu ra:** File `crates/jx2-combat/src/net_sync.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Khi click chuột phải vào quái vật, nhân vật tự động quay mặt về phía quái, vung chiêu và gửi gói tin lên server.
  - [ ] Nhận gói tin sát thương từ server và kích hoạt nảy số máu trên đầu quái.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-combat --test net_combat_tests
  ```

---

### TASK-13-07: Đóng gói Thanh Phím Tắt Võ Công (QuickSlot Bar) & Hoàn thiện Combat
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Hoàn thiện bảng gán chiêu thức chuột trái/phải, phím số 1-8 và xuất bản crate `jx2-combat`.
- **Tài liệu tham chiếu:** Bảng kỹ năng F5 và thanh QuickSlot đáy màn hình.
- **Đầu vào:** Sự kiện bàn phím từ `jx2-app`.
- **Đầu ra:** File `crates/jx2-combat/src/quickslot.rs` và `crates/jx2-combat/src/lib.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Bấm phím 1-8 thi triển ngay kỹ năng đã gán.
  - [ ] Bấm phím F1-F8 thay đổi kỹ năng gán trên chuột trái/phải.
  - [ ] Xuất bản bản build alpha của crate `jx2-combat`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-combat
  ```

