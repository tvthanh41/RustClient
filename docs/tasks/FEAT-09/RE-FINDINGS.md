# FEAT-09 — HỒ SƠ NGHIÊN CỨU ĐẢO NGƯỢC (REVERSE ENGINEERING FINDINGS)
## Hệ Thống Âm Thanh SFX & Nhạc Nền BGM — Bằng chứng & Đặc tả kỹ thuật gốc

> **Mục đích:** Lưu vết toàn bộ bằng chứng tái lập được (hash, VA, offset, lệnh) để các task FEAT-09 không phải chạy lại RE.
> **Ngày thực hiện:** `2026-11-07`
> **Công cụ:** REA 6.8+ (Ghidra 12.1.4 headless) + Python 3 (phân tích PAK/WAV/MP3 offline).
> **Phạm vi tra cứu:** `D:\Games\Volam\Client-2021-Offline-Original` (bản 2021 duy nhất).

---

## 1. Danh Tính Artifact

| Đối tượng | SHA-256 / Định danh | Ghi chú |
| :--- | :--- | :--- |
| `sound.dll` | `39E1ED7C3ACEF598E30686F24642B160B9EBAA3FB7BA73BD93BF92CFCC5CC7A2` | 95.744 bytes, PE32 x86, ImageBase `0x10000000`, **không pack** (.text entropy thấp, 5 section chuẩn) |
| `sound.dll` PDB ref | `Sound.pdb` GUID `dc91bfac-acdd-4785-a492-beee3af71913`, age `1` | PDB **không có** trong client ⇒ tên hàm gốc bị mất, phải khôi phục từ RTTI + call graph |
| `z.exe` | `AFE4528B548AC1D502B3C9F5308DF42676679E78D1FD975E168D3A350EC74A52` | 5.243.392 bytes, **bị pack Enigma** — import table chỉ còn stub |
| `data\sound.pak` | 876 entries (EOPI) | 65.841.915 bytes — toàn bộ WAV hiệu ứng |
| `data\music.pak` | 52 entries (EOPI) | 97.723.878 bytes — toàn bộ MP3 nhạc nền |
| `data\settings.pak` | 351 entries | chứa `\settings\sound_list.txt`, `\settings\music_list.ini` |
| `data\settings_c.pak` | 777 entries | bản override `_c` (client) — chứa cùng 2 tệp cấu hình âm thanh trên |

**Không tồn tại** file âm thanh rời ngoài PAK (quét đệ quy `*.wav`, `*.mp3` ⇒ 0 hit) và **không tồn tại `mpglib.dll`** (xem §4.6).

### 1.1. Bản đồ segment của `sound.dll`

| Segment | VA | Kích thước |
| :--- | :--- | ---: |
| `Headers` | `0x10000000` | 1.024 |
| `.text` | `0x10001000` – `0x1000e5d0` | 54.608 |
| `.rdata` | `0x1000f000` – `0x10010e40` | 7.741 |
| `.data` | `0x10011000` – `0x1001fd28` | 60.712 |
| `.rsrc` | `0x10020000` | 688 |
| `.reloc` | `0x10021000` | 4.748 |

Thống kê Ghidra: **313 procedure**, **135 string** được định nghĩa.

---

## 2. Xuất Khẩu Duy Nhất (Export)

```
CreateSoundShell  @ 0x10003030  (ordinal 1, RVA 0x3030)
```

```
puVar1 = operator_new(0x1a4);          // 420 bytes = sizeof(KSoundShell)
if (puVar1) return KSoundShell::ctor(puVar1);   // FUN_100030e0
return NULL;
```

`FUN_100030e0` (ctor) ghi `*this = KSoundShell::vftable (0x1000f780)`, sau đó khởi tạo lần lượt:
`FUN_10003170` (base `ISoundShell`), `FUN_100012f0(this+4)` (**KMp3Music**), `KObjCache::KObjCache(this+0x178)`, `FUN_10001000(this+0x19c)` (DirectSound singleton).

> ⇒ `ISoundShell` là **interface ảo duy nhất** mà client (z.exe) dùng. Toàn bộ API âm thanh gói trong 12 slot vtable bên dưới.

---

## 3. Interface `ISoundShell` — 12 Phương Thức Ảo (Bằng Chứng RTTI)

RTTI classes tìm thấy trong `sound.dll` (quét COL → TypeDescriptor):

| Lớp | vftable | Số slot | Ghi chú |
| :--- | ---: | ---: | :--- |
| `ISoundShell` (abstract) | `0x1000f7b4` | 12 | toàn bộ trỏ `_purecall` (`0x1000dabc`) |
| `KSoundShell` | `0x1000f780` | 12 | hiện thực |
| `KMusic` (base) | `0x1000f6a4` | 20 | engine phát nhạc nền |
| `KMp3Music` | `0x1000f39c` | 27 | MP3 decoder nhúng |
| `KMpgMusic` | `0x1000f55c` | 24 | dùng `mpglib.dll` (không có trong client) |

`KWavSound` / `KWavFile` / `KWavMusic` **không có RTTI** (không polymorphic) — tên chỉ xuất hiện trong chuỗi log.

### 3.1. Bảng slot `ISoundShell` (thứ tự vtable = thứ tự khai báo)

| # | Địa chỉ | Chữ ký suy ra (theo ngữ nghĩa mã máy) | Bằng chứng |
| :-: | ---: | :--- | :--- |
| 0 | `0x10002da0` | `virtual ~ISoundShell()` (scalar deleting dtor) | gọi `FUN_10003080(this,1)` |
| 1 | `0x10002d20` | `bool Init(HWND hwnd)` | `FUN_10001050(this+0x19C, hwnd)`; nếu ok → `KObjCache::Init(cache, create=0x10002de0, destroy=0x10002ee0, isFree=0x10002f50)`; nếu fail log `"SoundShell\tDirectSound Init Failed!"` |
| 2 | `0x10002b50` | `void PlaySfx(const char* name, int pan, int volume, int loop)` | `KObjCache::GetObj(name)` → `FUN_10003f40(obj, pan, volume, loop)`; **bỏ qua nếu `volume <= -10000`** |
| 3 | `0x10002c20` | `void StopSfx(const char* name)` | nếu `IsSfxPlaying` → `FUN_10004090(obj)` |
| 4 | `0x10002cd0` | `void SetSfxVolume(const char* name, int volume)` | `FUN_10004120(obj, volume)` |
| 5 | `0x10002f70` | `bool IsSfxPlaying(const char* name)` | `FUN_10004170(obj)` |
| 6 | `0x10003000` | `void StopAllSfx(void)` | `KObjCache::ActionForAllObj(cache, FUN_10002f30 /*stop*/)` |
| 7 | `0x10002bb0` | `void PlayMusic(const char* file, int loop)` | `music->vtable[1](file)` (Open) → nếu 0: log `"SoundShell\tCan't open mp3file"`; nếu ok: `music->vtable[3](loop)` |
| 8 | `0x10002c80` | `void StopMusic(void)` | `music->vtable[4]()` |
| 9 | `0x10002ca0` | `void SetMusicVolume(int)` | `music->vtable[6](v)` |
| 10 | `0x10002fd0` | `bool IsMusicPlaying(void)` | `music->vtable[8]()` |
| 11 | `0x10002ff0` | `void Noop(void)` | thân hàm rỗng (slot dự phòng) |

### 3.2. Đơn vị tham số (quan trọng)

- `pan`: **`-10000 .. +10000`** (DirectSound `SetPan`, đơn vị 1/100 dB mỗi bên).
- `volume`: **`-10000 .. 0`** (`DSBVOLUME_MIN..DSBVOLUME_MAX`); `-10000` = im lặng tuyệt đối ⇒ engine **cắt sớm** không phát.
- `loop`: `BOOL` (0/1) — truyền vào `IDirectSoundBuffer::Play(..., dwFlags=loop ? 1 : 0)`.
- Không có tham số toạ độ: **`sound.dll` không biết gì về 2D/3D**.

---

## 4. Đường Đi SFX (`KWavSound`)

### 4.1. Nạp (`FUN_10003ae0`)

1. `FUN_10002a90(DAT_100172e0)` → con trỏ `IDirectSound*` toàn cục.
2. `FUN_10003500(&wav, name)` → mở WAV qua VFS (**`g_OpenFile` của `shiina.dll`**) + parse header.
3. Tạo secondary buffer `DSBUFFERDESC`:
   - `dwSize = 0x24`, **`dwFlags = 0x000000C8`** = `DSBCAPS_CTRLPAN(0x40) | DSBCAPS_CTRLVOLUME(0x80) | DSBCAPS_LOCSOFTWARE(0x08)`
   - `dwBufferBytes = WAV data size` (nạp **toàn bộ** PCM vào RAM)
4. `Lock(0, size, ...)` → memcpy toàn bộ PCM → `Unlock`.
5. Nhân bản: `for i in 1..2: IDirectSound::DuplicateSoundBuffer(ds, buf0, &this[i])`.

> ⇒ Mỗi tên âm thanh = **1 đối tượng 12 byte** (3 con trỏ buffer) ⇒ **tối đa 3 voice đồng thời cho cùng một file**, preload 100% vào RAM (độ trễ phát ≈ 0).

### 4.2. Phát (`FUN_10003f40`, được `PlaySfx` gọi)

```
idx = FUN_10003e20(obj);           // tìm buffer rảnh trong 3; -1 nếu hết
if (idx >= 3 || idx == -1) { log "SoundShell\tCan't get free buffer!"; return; }
buf.SetCurrentPosition(0);
buf.SetPan(pan);      // lỗi → log "KWavSound::SetPan ERROR!"
buf.SetVolume(vol);   // lỗi → log "KWavSound::SetVolume ERROR!"
buf.Play(0, 0, loop); // lỗi → log "KWavSound::Play ERROR!"
```

Các offset vtable `IDirectSoundBuffer` dùng trong mã: `+0x30 Play`, `+0x34 SetCurrentPosition`, `+0x3C SetVolume`, `+0x40 SetPan`, `+0x48 Stop`, `+0x24 GetStatus`, `+0x2C Lock`, `+0x4C Unlock` — khớp 100% COM interface của DirectSound.

### 4.3. Dừng / Đổi volume / Truy vấn

| Hàm | Vai trò |
| :--- | :--- |
| `FUN_10004090(obj)` | tìm buffer đang chạy (`FUN_10003eb0`) → `Stop()` |
| `FUN_10004120(obj, vol)` | `SetVolume(vol)` trên buffer đang chạy |
| `FUN_10004170(obj)` | trả `1` nếu tồn tại buffer đang chạy |
| `FUN_10002f30(obj)` | callback "stop" cho `StopAllSfx` |

### 4.4. Cache đối tượng (`KObjCache` — import từ `shiina.dll`)

- API dùng: `KObjCache::Init(create, destroy, isFree)`, `GetObj(name, &out, &flag)`, `ActionForAllObj(fn, ctx)`, `FreeAllObj()`.
- `create = FUN_10002de0(name,&out)` → `new(0xc)` + `FUN_10003aa0` (ctor) + `FUN_10003ae0` (load WAV).
- `destroy = FUN_10002ee0(obj)` → `FUN_10003db0` (giải phóng buffer) + `delete`.
- `isFree = FUN_10002f50(obj)` → trả `!IsPlaying` ⇒ **cache chỉ giải phóng đối tượng khi không còn phát**.

### 4.5. Định dạng WAV thực tế trong `sound.pak` (875/876 parse được)

| Tag | Kênh | Sample rate | Bit | Số file |
| ---: | :-: | ---: | :-: | ---: |
| 1 (PCM) | 1 | 22050 | 16 | 333 |
| 1 | 2 | 22050 | 16 | 154 |
| 1 | 1 | 11025 | **8** | 104 |
| 1 | 1 | 44100 | 16 | 67 |
| 1 | 2 | 11025 | 16 | 60 |
| 1 | 2 | 16000 | 16 | 45 |
| 1 | 2 | 44100 | 16 | 32 |
| 1 | 1 | 11025 | 16 | 26 |
| 1 | 1 | 22050 | **8** | 17 |
| 1 | 1 | 32000 | 16 | 13 |
| 1 | 2 | 8000 | 16 | 9 |
| 1 | 2 | 6000 | 16 | 5 |
| **85 (0x55 = MP3-in-WAV)** | 2 | 22050 | – | **2** |
| 1 | 1 | 22255 / 11127 / 11000 / 5500 | 8/16 | 7 (rate lạ) |
| **3 (IEEE float)** | 2 | 44100 | 32 | **1** |

- Tổng thời lượng SFX: **21,5 phút**; độ dài 0,03 s – 14,96 s (trung bình 1,47 s).
- 1 file không parse được bằng script Python (hash `a8acd538`) — **đã xác định khi làm Task-09-01: đó là AIFF** (`FORM....AIFF`), không phải WAV. Xem đính chính §10.
- Nén trong PAK: **644 entry `0x20000000` (aPLib/NRV2B)**, **232 entry raw** ⇒ `jx2-vfs::decompress_nrv2b` đã đủ.

### 4.6. Nhánh chết `KMpgMusic` / `mpglib.dll`

`KMpgMusic` nạp động `"\mpglib.dll"` (`LoadLibraryA`) và `GetProcAddress("mp3_decode_init"/"mp3_decode_head"/"mp3_decode_data")`.
**`mpglib.dll` không tồn tại trong client** và `KSoundShell` khởi tạo **`KMp3Music`** (`FUN_100012f0` ghi `KMp3Music::vftable`) ⇒ nhánh `mpglib` là **code chết**, không cần tái tạo.

---

## 5. Đường Đi Nhạc Nền (`KMusic` / `KMp3Music`)

### 5.1. Bảng slot `KMusic` (20 slot, dùng chung bởi `KMp3Music`)

| # | Địa chỉ | Ngữ nghĩa |
| :-: | ---: | :--- |
| 0 | `0x10002a60` | dtor (scalar deleting) |
| 1 | `0x100022c0` | `Open(file)` — base trả `0`; `KMp3Music` override `0x10001360` |
| 2 | `0x10002370` | `Close()`: `Stop` → `SetEvent(h[16])` → `KThread::Destroy` → Close → release |
| 3 | `0x10002940` | `Play(BOOL loop)`: `buf.Play(0,0,1 /*LOOPING*/)`; `this+0x48 = loop` |
| 4 | `0x10002980` | `Stop()`: `buf.Stop()` |
| 5 | `0x10002a50` | no-op (hook sau khi hết dữ liệu) |
| 6 | `0x10002a10` | `SetVolume(vol)`: lưu `this+0x58`, `buf.SetVolume(vol)` |
| 7 | `0x10002730` | **luồng stream**: `WaitForMultipleObjects(3 events)` → gọi slot 17 |
| 8 | `0x100029b0` | `IsPlaying()`: `GetStatus`; `PLAYING(1)` và không `BUFFERLOST(2)` |
| 9 | `0x100022d0` | `Start()`: tính buffer size → tạo buffer → tạo event → set notification → tạo thread |
| 10 | `0x100023d0` | *(chưa giải mã — ngoài phạm vi FEAT-09)* |
| 11 | `0x100023e0` | `CreateSoundBuffer()`: `DSBUFFERDESC{dwSize=0x24, dwFlags=0x18188, bytes=this+0x44, fmt=this+4}` |
| 12 | `0x100024d0` | `ReleaseBuffer()` |
| 13 | `0x10002600` | `SetNotificationPositions()`: 2 mốc `{0, ev0}` và `{size/2, ev1}` qua `IDirectSoundNotify` |
| 14 | `0x100026e0` | `ReleaseNotify()` |
| 15 | `0x10002520` | tạo 3 `CreateEventA` (thủ công, auto-reset = FALSE) |
| 16 | `0x100025a0` | đóng 3 event |
| 17 | `0x10002780` | **refill nửa buffer** (xem §5.3) |
| 18 | `0x10002890` | *(chưa giải mã)* |
| 19 | `0x10002930` | trả `0` (base stub) |

`KMp3Music` thêm 7 slot (20..26): `0x100015a0` (init decode), `0x10001900` (refill bitstream), `0x100017f0` (decode vào đích), `0x100014e0`/`0x10001540`/`0x10001570` (open/read/reset file), `0x100014a0`.

### 5.2. Cấu hình buffer nhạc (bằng chứng `0x100024d0`/`0x100023e0`/`0x10002600`)

- `dwFlags = 0x00018188` = `DSBCAPS_GETCURRENTPOSITION2(0x10000) | DSBCAPS_GLOBALFOCUS(0x8000) | DSBCAPS_CTRLPOSITIONNOTIFY(0x100) | DSBCAPS_CTRLVOLUME(0x80) | DSBCAPS_LOCSOFTWARE(0x08)`
  ⇒ **không có `DSBCAPS_CTRLPAN`** ⇒ nhạc nền luôn ở giữa (đúng thiết kế BGM).
- Buffer double-buffer, 2 notification tại offset `0` và `size/2`, mỗi nửa được refill bởi thread riêng ⇒ **stream liên tục, không click**.
- `KMp3Music::Open` (`0x10001360`): nếu đang mở → `Close()`; `vtable[0x5c]` (mở file), `vtable[0x50]` (init decode), `vtable[0x24]` (start) ⇒ **Open tự động chuẩn bị + start thread decode**, `Play` chỉ ra lệnh cho DirectSound phát.
- Giải mã frame-by-frame: `FUN_10004250(bits_ptr, dst)` trả `(bytes_written << 32) | consumed`; refill bitstream 60.000 byte (`malloc(60000)`) qua `FUN_10001900`.
- Hết dữ liệu: `FUN_10002780` zero-fill phần thiếu; nếu `this+0x48 == 0` (loop tắt) → gọi slot 4 = `Stop()`.
- Định dạng output của `KMp3Music::init` (`0x100015a0`): ghi `WAVEFORMATEX` = `{ wFormatTag=1 (PCM), nChannels, nSamplesPerSec, nAvgBytesPerSec, nBlockAlign, wBitsPerSample=16 }` **theo đúng thông số file MP3** (không resample).

### 5.3. Vòng đời phát nhạc

```
PlayMusic(path, loop)
  → KMp3Music::Open(path)      // mở file VFS, đọc frame header, cấp buffer DS + 3 event + thread
  → KMusic::Play(loop)          // buf.Play(LOOPING) + ghi cờ loop
      thread: WaitForMultipleObjects → refill(half) → decode → Unlock
      EOF & loop==0 → Stop()
StopMusic()  → KMusic::Stop()   // buf.Stop(); thread vẫn sống tới Close()
SetMusicVolume(v) → buf.SetVolume(v)    // -10000..0
IsMusicPlaying() → GetStatus & PLAYING && !BUFFERLOST
```

### 5.4. Định dạng MP3 thực tế (`music.pak`, 52 entry)

- 33 entry raw MP3 (frame sync `FF FB`/`FF F3`, 1 entry có `ID3\x03`).
- 19 entry bọc trong container **`MultiFrame` (`0x10000000`)**: `{u32 nFrag; u32 infoOffset}` + các fragment (mỗi fragment có thể raw hoặc aPLib) + bảng info `nFrag × 12 byte` ở cuối. **`jx2-vfs::decompress_frame` đã hỗ trợ đúng định dạng này** (đã kiểm chứng: 19/19 entry giải nén thành công, `usize` khớp tổng fragment).
- Bitrate/sample rate: MPEG-1 Layer III (`FF FB`) và MPEG-2 Layer III (`FF F3`, 22.050 Hz) — tên file có hậu tố `22k`/`44k` phản ánh điều này.

---

## 6. Định Dạng Output Gốc (Primary Buffer)

`FUN_100011d0` (CreatePrimarySoundBuffer):

```
WAVEFORMATEX {
  wFormatTag      = 1      // PCM
  nChannels       = 2      // stereo
  nSamplesPerSec  = 0x5622 // 22050 Hz
  nAvgBytesPerSec = 0x15888// 88200 B/s
  nBlockAlign     = 4
  wBitsPerSample  = 16
}
```

> ⇒ **Engine gốc mix toàn bộ ở 22.050 Hz / 16-bit / stereo.** Mọi file 44.1k/32k/16k/11.025k đều được DirectSound resample về 22.05k.
> Đây là thông số **bắt buộc ghi vào tài liệu** để so sánh chất lượng; bản Rust hiện đại sẽ dùng 48 kHz f32 (xem Task-09-01).

---

## 7. Không Gian Hoá Âm Thanh — Sự Thật & Giới Hạn

| Câu hỏi | Kết luận | Bằng chứng |
| :--- | :--- | :--- |
| `sound.dll` có tính khoảng cách (distance attenuation)? | **KHÔNG** | chỉ có `SetPan` (`+0x40`) và `SetVolume` (`+0x3C`); không có toạ độ trong 12 slot `ISoundShell`; không có `DSBCAPS_CTRL3D` (0x10) |
| `sound.dll` có 3D/HRTF? | **KHÔNG** | buffer flags `0x0C8` (pan+volume), không `CTRL3D`; không import `Dsound3D`/`X3DAudio` |
| Vậy pan/volume theo toạ độ do đâu? | **Do `z.exe` (client) tính rồi truyền pan/volume vào `PlaySfx`** | interface chỉ nhận `pan`/`volume`; `z.exe` bị Enigma nên **chưa đọc được công thức** |
| Công thức gốc? | **CHƯA XÁC ĐỊNH** (unknown có kiểm soát) | xem kế hoạch kiểm chứng trong `Task-09-04.md` §4 |

> [!IMPORTANT]
> Theo quy tắc phủ định kép: đã kiểm tra (a) toàn bộ 135 string, (b) toàn bộ 313 function, (c) bảng import, (d) RTTI ⇒ không có mã toạ độ trong `sound.dll`. Kết luận **"không có trong DLL"** là kết luận có bằng chứng; còn **"công thức của client"** là **chưa xác định**, sẽ tái tạo theo thiết kế riêng (có thể đối chứng bằng Frida ở task tương lai).

---

## 8. Dữ Liệu Âm Thanh Trong PAK (Đặc tả cho Rust)

### 8.1. `\settings\music_list.ini` — bảng map → nhạc nền

- **Hash:** `b5e0487a` · **Kích thước:** 8.337 bytes · có trong **cả** `settings.pak` (#253) và `settings_c.pak` (#542).
- Cấu trúc 2 section:

```ini
[LIST]
Music_001=music\xiong22k.mp3
Music_002=music\xiangcun22k.mp3
...
Music_055=music\越语三生三世.mp3

[MAP]
;100=江南区\泉州
Map_100=2          ; → Music_002 = music\xiangcun22k.mp3
Map_152=35         ; → Music_035 = music\mpmingjiao.mp3 (Minh Giáo)
...
```

- **`[MAP]` có ~200 dòng** `Map_<mapId>=<musicIndex>`; `mapId` khớp mã bản đồ trong `maps.pak`/server (`100,101,...6014`).
- Một số giá trị đặc biệt: `=11` (đám cưới), `=44/45/46/47` (công thành), `=26..29` (bí cảnh), `=35` (Minh Giáo).
- Tên file có **ký tự CJK GBK** (ví dụ `011-野花-背景音乐.mp3`) ⇒ hash phải tính trên **byte GBK gốc**, không phải UTF-8.

### 8.2. `\settings\sound_list.txt` — bảng âm thanh UI/Game

- **Hash:** `dc56e8d3` · **1.601 bytes** · `settings.pak` + `settings_c.pak`.
- `[Ui] 0..15`: tiếng đăng nhập, NPC chào, click, mở giao diện, **`\Sound\IB\上锁.wav`, `交易失败.wav`, `交易成功.wav`, `数量选择.wav`, `欢迎光临.WAV`, `翻书.wav`, `选中.wav`**.
- `[Game] 0..13`: tiếng mặc/tháo trang bị theo loại (giáp/vũ khí/ngọc/tiêu), lên cấp, mở rương, đóng rương, dùng vũ khí.
- Đây là **đặc tả ngữ nghĩa SFX UI** có sẵn comment tiếng Việt trong dữ liệu.

### 8.3. Bảng âm thanh nhân vật/quái (settings.pak hash `5542078b`, 15.058 bytes)

Dạng TSV, mỗi dòng: `Tên | (trống) | ... | w1 (đi) | r1 (chạy) | bh1 | d1 (chết) | a1 (đánh 1) | a2 (đánh 2) | ...`

- Dòng người chơi: `rol_ma1_*` (nam thường), `rol_ma2_*` (nam thường 2), `rol_fm1_*` (nữ), `rol_fm2_*` (nữ 2).
- Dòng quái: `mon_NNNx_a1/d1/w1/bh1.wav` (~200 dòng).
- Tiếng môi trường: `nat_bird.wav`, `nat_falls.wav`, `nat_river.wav`.

### 8.4. Bảng âm thanh UI/ngẫu nhiên (settings.pak hash `ae71ff87`, 8.263 bytes)

Chứa khoá `RandSound*`, `CoureSound`, `ResultSound`, `NoOverSound`, `ActiveSoundMale/Female`, `SoundWaitTime`, `FlySound`, `CollisionSound`, `VanishSound`, `ProcessSound`, `SuccessSound`, `SpecialSound`… (dùng cho chiến đấu/hoạt ảnh — FEAT-13).

### 8.5. UI Tuỳ chọn âm lượng (ui.pak hash `a6e77a63`, 8.049 bytes)

```ini
[TxtMusic]  $Text=Nhạc          ; nhãn "Nhạc"
[TxtSound]  $Text=...           ; nhãn "Âm thanh"
[BtnMusicDown]/[BtnMusicUp]     ; nút -/+ (SendHoldMsg=1: giữ để tăng/giảm liên tục)
[BtnSoundDown]/[BtnSoundUp]
[ScrollMusic] Min=0  Max=100  PageSize=10  SlideBegin=8  SlideEnd=131
[ScrollSound] Min=0  Max=100  PageSize=10
```

> ⇒ **Thang âm lượng gốc = 0..100 (số nguyên), hai kênh độc lập: Music và Sound.**

### 8.6. Lưu trữ cấu hình âm lượng — CHƯA XÁC ĐỊNH

- **Không** có khoá `volume`/`音量` trong toàn bộ 3.552 entry text của `settings.pak`, `settings_c.pak`, `ui.pak`, `script.pak` (ASCII + GBK).
- `config.ini` (root) không có mục âm thanh.
- `UserData\uiCommon.ini` có `[Options] option_00..option_10` (bảng tuỳ chọn chung) — **nghi vấn** là nơi lưu, nhưng chưa chứng minh được index nào là nhạc/âm thanh (client `z.exe` bị pack).
- `UserData\<id>\UiConfig.ini` (47 KB) **không** chứa `Music`/`Sound`.
- ⇒ Kết luận: **chưa thấy + giả thuyết** (registry `HKCU\Software\...` hoặc `uiCommon.ini`) → FEAT-09 tự định nghĩa nơi lưu (xem Task-09-03), có kèm ghi chú tương thích.

### 8.7. Nhạc màn hình đăng nhập

`ui.pak` hash `7a1db3e6` (Login/JustLaunched config):

```ini
TitleMusicCount=2
TitleMusic_0=\music\越语三生三世.mp3
TitleMusic_1=\music\越语剑侠情缘.mp3
```

> ⇒ màn login chọn **ngẫu nhiên** 1 trong 2 bản, phát lặp tới khi vào game.

### 8.8. Bảng tên ↔ hash (mẫu kiểm chứng — dùng làm fixture test)

| Đường dẫn ảo | Hash (`g_FileNameHash`) | Nguồn |
| :--- | ---: | :--- |
| `\music\Music150.mp3` | `0x1d7a03a2` | `music_list.ini` |
| `\music\mpemei.mp3` | `0x4f47bf7f` | `music_list.ini` |
| `\music\mpmingjiao.mp3` | `0x3e3b5645` | `music_list.ini` |
| `\music\xiangcun22k.mp3` | `0x485e8b72` | `music_list.ini` |
| `\music\jiehun.mp3` | `0xf95ac16c` | `music_list.ini` |
| `\music\piaoyi44k.mp3` | `0x46cceaf8` | `music_list.ini` |
| `\sound\sound_i008.wav` | `0x93192a2b` | `sound_list.txt` |
| `\sound\sound_i016.wav` | `0x8927475d` | `sound_list.txt` |
| `\sound\sound_i017.wav` | `0x8b9697bc` | `sound_list.txt` |

Đã đối chiếu: **32/52** hash của `music.pak` và **26/876** hash của `sound.pak` resolve được thành tên từ dữ liệu text (phần còn lại là âm thanh quái/vũ khí không được tham chiếu trong config — sẽ resolve dần khi làm FEAT-11/13).

---

## 9. Ma Trận Bằng Chứng REA (Evidence IDs)

| Evidence ID | Nội dung |
| :--- | :--- |
| `ev_77c27acb…a7d73a3` | Export `CreateSoundShell` (inspect_native_exports) |
| `ev_201c22a2…1c774d3` | Import table `sound.dll` (DSOUND ord 1, shiina KObjCache/KThread/g_OpenFile) |
| `ev_5cb9c600…b162425` | Toàn bộ 135 string (tên lớp, câu log, `mpglib.dll`) |
| `ev_5de8a992…a417c2c` | Binary overview (segment, 313 proc, PDB ref) |
| `ev_74a0c74a…e84fded9` | Dossier `CreateSoundShell` (new 0x1A4) |
| `ev_4cf3af28…884db1b` | Ctor `KSoundShell` (gán vftable, KMp3Music @+4, KObjCache @+0x178) |
| `ev_b9f4ea76…c1ce85ac` | Assembly ctor (xác nhận `0x1000f780`) |
| `ev_9a5a3d74…17a1c932` | Xref `KSoundShell::vftable` |
| `ev_c5d7daac…815390a87` | Decompile slot 0..5 `ISoundShell` |
| `ev_63d12fd9…9cddfaf4ee` | Decompile slot 6..11 `ISoundShell` |
| `ev_62f47f3b…a1645274` | Decompile `KWavSound` Play/Stop/SetVolume/IsPlaying + cache callbacks |
| `ev_f3e70a60…c8434edb` | `KWavSound::Load` (DSBUFFERDESC 0xC8, Lock/Unlock, DuplicateSoundBuffer ×2) |
| `ev_8777e980…3b830b17` | Decompile slot 0..9 `KMusic` (Play/Stop/SetVolume/IsPlaying/thread) |
| `ev_fb3fd93c…f5354683` | Decompile override `KMp3Music` (Open/Close/dtor) |
| `ev_67959bf2…3a3ab744` | Ctor `KMp3Music`, luồng stream, `KWavMusic::CreateSoundBuffer` |
| `ev_9fb234d6…0949586` | Refill nửa buffer + tạo/huỷ 3 event |
| `ev_28a9355d…0acf2ccc` | Init decode MP3 (buffer 60.000 B, WAVEFORMATEX) + decode loop |
| `ev_130cc5ce…08771ad` | `DirectSound init` + refill bitstream MP3 |
| `ev_78fd706b…54f7a9cb` | **Primary buffer format 22050 Hz / 16-bit / stereo** |
| `ev_fc720035…09a780d5` | Import table `z.exe` (chỉ stub Enigma) |

> Ghi chú: các kết luận về **dữ liệu** (PAK/WAV/MP3/config) được tái lập bằng script Python thuần (đọc file gốc + `jx2-vfs` algorithm), không phụ thuộc REA; mọi hash/độ dài trong tài liệu này đều đo lại được.

---

## 10. Đính Chính So Với Tài Liệu Cấp Cao `FEAT-09-AUDIO-ENGINE.md`

| Điểm trong tài liệu cũ | Thực tế đo được | Xử lý |
| :--- | :--- | :--- |
| "Crossfade 1.5 giây khi chuyển map" | **Không có trong `sound.dll`**: `PlayMusic` mở bài mới + `Play`, `StopMusic` dừng ngay; volume chỉ là `SetVolume` tuyệt đối, không ramp | Giữ crossfade như **cải tiến chủ động** (Task-09-03), ghi rõ là enhancement |
| "Nạp `.wav` từ `data/sound.pak`" | Đúng — nhưng **644/876 file nén aPLib**, phải giải nén qua `jx2-vfs` | Đưa vào Task-09-01/02 |
| "Giới hạn 16 âm thanh đồng thời" | Gốc: **3 voice / mỗi tên âm thanh**, không có giới hạn tổng trong DLL | Giữ 3/name (fidelity) + thêm global cap 32 (hiện đại) |
| "Không gian hoá 2D/3D trong `sound.dll`" | DLL **chỉ nhận pan/volume**; tính toán nằm ở client (packed) | Task-09-04 tự thiết kế + ghi rõ "inferred" |
| "Đọc/lưu âm lượng vào `config.ini`" | **Không** có trong `config.ini`; thang 0..100 đến từ UI panel | Task-09-03 định nghĩa nơi lưu mới |
| `kira` **hoặc** `rodio` | Cả hai khả dụng (kira 0.12.6 / rodio 0.23.0, mạng crates.io OK). Đã kiểm chứng `kira` có `StaticSoundData::from_cursor` (đọc từ RAM), `.panning()`, `Decibels`+`Tween`, `loop_region`, `Track`+`effect`, module `backend` cho test | **Chốt `kira 0.12.6`** (người dùng duyệt 2026-11-07); toán pan/suy giảm vẫn do crate ta viết |

### 10.1. Đính chính bổ sung (2026-11-07, trong khi làm Task-09-01)

| Kết luận trước | Sự thật đo được | Nguồn |
| :--- | :--- | :--- |
| `sound.pak`: 875 WAV + 1 file "không parse được" | 1 entry đó là **AIFF** (`FORM....AIFF`, hash `a8acd538`); 2 entry còn lại là **MP3‑in‑WAV** (`wFormatTag=0x0055`). Bật `kira/aiff` + bóc chunk `data` cho MP3‑in‑WAV ⇒ **876/876 entry giải mã được** (0 lỗi) | `cargo run -p jx2-audio --example decode_probe --release` (Task-09-01) |
