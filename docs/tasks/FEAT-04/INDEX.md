# CHỈ MỤC NHIỆM VỤ FEAT-04: TẦNG MẠNG TCP, MÃ HÓA & QUẢN LÝ PHIÊN (SESSION)
## Token-Efficient Task Index for FEAT-04

> **Hướng dẫn cho AI Agent:**
> - Khi thực hiện tính năng `FEAT-04`, Agent **CHỈ CẦN ĐỌC FILE NÀY** để tra cứu task đang chờ (`[ ]`), sau đó chỉ nạp file `Task-04-YY.md` tương ứng.
> - Sau khi hoàn thành mỗi task, cập nhật dấu `[x]` vào bảng dưới đây và vào [`docs/tasks/MASTER_TASK_INDEX.md`](../MASTER_TASK_INDEX.md).

---

### 📌 Bảng Tiến Độ Nhiệm Vụ FEAT-04

| Mã Task | Tên Nhiệm Vụ | Thời Lượng | Ưu Tiên | Trạng Thái | File Đặc Tả Chi Tiết |
| :---: | :--- | :---: | :---: | :---: | :--- |
| **TASK-04-01** | Cài đặt bộ đóng khung Packet Framer và Ring Buffer | 4.0h | P0 | `[x]` | [`Task-04-01.md`](Task-04-01.md) |
| **TASK-04-02** | Cài đặt thuật toán mã hóa Kingsoft Stream Cipher Mode 0 & S-Box 5679 | 4.5h | P0 | `[x]` | [`Task-04-02.md`](Task-04-02.md) |
| **TASK-04-03** | Cài đặt thuật toán sinh & kiểm chứng IdentifyCode (KSG_Gen/Verify) | 3.5h | P0 | `[x]` | [`Task-04-03.md`](Task-04-03.md) |
| **TASK-04-04** | Xây dựng cơ chế bắt tay bảo mật Handshake & Ping Heartbeat | 4.0h | P0 | `[x]` | [`Task-04-04.md`](Task-04-04.md) |
| **TASK-04-05** | Xây dựng Client TCP bất đồng bộ bằng Tokio và NetworkSession | 4.5h | P0 | `[x]` | [`Task-04-05.md`](Task-04-05.md) |
| **TASK-04-06** | Khắc phục toàn diện các lỗi nhị phân P0, P1, P2 trong FEAT-04 (jx2-net) | 4.5h | P0 | `[x]` | [`Task-04-06.md`](Task-04-06.md) |
| **TASK-04-07-01** | Fix NetworkSession Heartbeat TimedOut & Drop Task Leaks, Add DNS connect_host, and Document handshake.rs Mode != 0 Parity | 2.0h | P2 | `[ ]` | [`Task-04-07-01.md`](Task-04-07-01.md) |
| **TASK-04-07-02** | Add Bishop 2FA (S2C 0x8a, C2S 0x5d/0x5e) and AntiPlug (C2S 0x49) Protocol Codecs | 2.0h | P2 | `[ ]` | [`Task-04-07-02.md`](Task-04-07-02.md) |

**Tổng thời lượng ước tính:** ~29.0 giờ (8 sessions).

