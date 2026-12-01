# VoiceMorph Studio

Ứng dụng Windows giúp thay đổi giọng nói, phát âm thanh và ghi âm ngay trên máy tính. VoiceMorph Studio hỗ trợ gửi giọng đã xử lý sang Discord hoặc ứng dụng gọi thoại thông qua mic ảo.

> **BẮT BUỘC CÀI VB-CABLE (VBCABLE)** để sử dụng chức năng mic ảo và gửi giọng đã xử lý sang ứng dụng khác. Bản Public Beta 0.1.2 kèm gói VB-CABLE chính thức; chọn cài driver trong bộ cài hoặc dùng **Install / repair driver** trong Settings → Virtual microphone. Khởi động lại Windows sau khi cài. Xem [giới hạn bản phát hành](PRODUCTION_READINESS.md).

## Tải ứng dụng — v0.1.2 Public Beta

[![Download VoiceMorph for Windows](https://img.shields.io/badge/Download-Windows%20x64-0078D4?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/BayHen/app-change-voice/releases/download/v0.1.2/VoiceMorph_v0.1.2_x64_Setup.exe)

- [Tải bộ cài Windows x64 (.exe)](https://github.com/BayHen/app-change-voice/releases/download/v0.1.2/VoiceMorph_v0.1.2_x64_Setup.exe) — tích hợp VB-CABLE.
- [Xem bản phát hành v0.1.2](https://github.com/BayHen/app-change-voice/releases/tag/v0.1.2) · [SHA-256](https://github.com/BayHen/app-change-voice/releases/download/v0.1.2/SHA256SUMS.txt) · [Tất cả bản phát hành](https://github.com/BayHen/app-change-voice/releases).

Chạy bộ cài và làm theo hướng dẫn; chọn cài VB-CABLE nếu cần mic ảo và chưa có driver tương thích. Bản này là Public Beta, chưa có chữ ký Authenticode của ứng dụng. Classic DSP không cần runtime AI; chuyển đổi giọng AI đang thử nghiệm và cần tải runtime/model riêng. Xem [ghi chú phát hành](https://github.com/BayHen/app-change-voice/releases/download/v0.1.2/RELEASE_NOTES.md) và [giới hạn kiểm định](https://github.com/BayHen/app-change-voice/releases/download/v0.1.2/PRODUCTION_READINESS.md).

## Tính năng chính

- **Voice Lab:** chọn preset, chỉnh cao độ (pitch), màu giọng (formant), EQ, âm lượng và giảm nhiễu.
- **Agent Voices:** lựa chọn và cấu hình các hồ sơ giọng.
- **AI Voice Studio:** chuyển đổi giọng bằng runtime w-okada và model tương thích, được thiết lập riêng.
- **Soundboard:** phát các đoạn âm thanh WAV.
- **Ghi âm:** ghi và xuất âm thanh sang tệp WAV.
- **Mic ảo:** chuyển giọng đã xử lý sang Discord qua VB-CABLE.

**Classic DSP** không cần Python hoặc model AI. Chức năng AI cần runtime, model và phần cứng phù hợp; chất lượng và độ trễ phụ thuộc cấu hình máy, thiết bị âm thanh và model sử dụng.

## Cài đặt và sử dụng

### Yêu cầu

- Windows 10/11, kiến trúc x64.
- Microphone và tai nghe.
- Microsoft Edge WebView2 Runtime.
- **VB-CABLE để sử dụng mic ảo.**

Người dùng bản EXE hoặc bộ cài có sẵn không cần cài Node.js, Rust hay công cụ biên dịch.

### Cài VB-CABLE — bắt buộc cho mic ảo

Bộ cài NSIS release candidate kèm VB-CABLE Pack46 và yêu cầu quyền quản trị khi cài.
VB-CABLE là donationware của [VB-Audio](https://www.vb-cable.com); mọi đóng góp đều được hoan nghênh.
Xem [điều khoản và ghi công](THIRD_PARTY_NOTICES.md). Chế độ cài driver im lặng chưa được xác minh;
runtime AI vẫn được quản lý riêng. Các bước tải thủ công bên dưới dành cho bản development.

1. Tải driver Windows từ [trang VB-CABLE chính thức của VB-Audio](https://vb-audio.com/Cable/).
2. Giải nén toàn bộ tệp.
3. Chạy chương trình cài đặt phù hợp với hệ thống bằng quyền quản trị viên (**Run as administrator**), sau đó làm theo hướng dẫn.
4. **Khởi động lại máy sau khi cài đặt.**
5. Kiểm tra danh sách thiết bị âm thanh của Windows có **CABLE Input** và **CABLE Output**.

Các bước cài driver và khởi động lại được hướng dẫn trên [trang chính thức của VB-Audio](https://vb-audio.com/Cable/).

### Kết nối với Discord

| Vị trí                                                                  | Thiết bị cần chọn                         |
| ----------------------------------------------------------------------- | ----------------------------------------- |
| VoiceMorph → Voice Lab → Microphone input                               | Microphone thật                           |
| VoiceMorph → Voice Lab → Audio output                                   | Tai nghe thật                             |
| VoiceMorph → Settings → Virtual microphone → VB-CABLE playback endpoint | **CABLE Input (VB-Audio Virtual Cable)**  |
| Discord → User Settings → Voice & Video → Input Device                  | **CABLE Output (VB-Audio Virtual Cable)** |
| Discord → User Settings → Voice & Video → Output Device                 | Tai nghe thật                             |

```text
Microphone thật → VoiceMorph xử lý giọng → CABLE Input
                                               ↓ VB-CABLE
                                          CABLE Output → Discord
```

**Chọn CABLE Input trong VoiceMorph, chọn CABLE Output làm microphone trong Discord.** Hai đầu phải thuộc cùng một cặp cáp.

### Bắt đầu sử dụng

1. Chọn mic thật, tai nghe thật và đầu cáp **CABLE Input** theo bảng trên.
2. Dùng **Classic DSP** để kiểm tra đường âm thanh cơ bản trước khi thiết lập AI.
3. Bật **Monitor** ở thanh dưới cùng để khởi động bộ máy âm thanh.
4. Vào phần mic ảo trong **Settings**, bấm **Start routing**.
5. Chọn preset trong **Voice Lab**, nói vào mic rồi dùng **Mic Test** của Discord để kiểm tra.

Nếu đổi đầu cáp khiến Monitor dừng, hãy bật lại Monitor rồi bấm Start routing. Dùng tai nghe khi nghe thử để tránh tiếng vọng.

## Khắc phục lỗi thường gặp

| Hiện tượng                                     | Cách kiểm tra                                                                                                     |
| ---------------------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| Không thấy CABLE Input / CABLE Output          | Cài VB-CABLE bằng quyền quản trị viên, khởi động lại máy rồi làm mới danh sách thiết bị.                          |
| Discord vẫn nhận giọng gốc                     | Đổi Input Device của Discord từ mic thật sang **CABLE Output**.                                                   |
| Discord không có tiếng                         | Kiểm tra mic thật trong VoiceMorph, Monitor đang bật, Start routing đang hoạt động và đầu cáp là **CABLE Input**. |
| Nghe tiếng vọng hoặc hú                        | Chọn tai nghe thật làm đầu ra; kiểm tra có nhiều đường nghe lại mic đang bật đồng thời hay không.                 |
| Tiếng rè, méo hoặc ngắt quãng                  | Giảm gain mic, thử Classic DSP và kiểm tra **Settings → Audio Quality Lab**.                                      |
| Giao diện web không dùng được âm thanh desktop | Chạy bằng `npm.cmd run tauri:dev` để có backend Tauri.                                                            |

## Phát triển từ mã nguồn

### Chuẩn bị môi trường

- Node.js LTS và npm.
- Rust stable, target `x86_64-pc-windows-msvc`.
- Visual Studio Build Tools với workload **Desktop development with C++**.
- Windows 10/11 SDK và Microsoft Edge WebView2 Runtime.
- LLVM/Clang có `libclang.dll`, phục vụ biên dịch thư viện xử lý âm thanh.
- **VB-CABLE nếu kiểm thử mic ảo.**

Xem [hướng dẫn thiết lập Windows](docs/SETUP_WINDOWS.md) để cấu hình chi tiết.

### Cài thư viện và chạy ứng dụng

Mở terminal tại thư mục dự án:

```powershell
npm.cmd install
npm.cmd run tauri:dev
```

Tài liệu dùng `npm.cmd` để tránh lỗi PowerShell chặn `npm.ps1`. Có thể dùng `npm` nếu terminal cho phép.

Lệnh `npm.cmd run dev` chỉ chạy giao diện Vite. Để sử dụng đầy đủ chức năng âm thanh desktop, dùng `npm.cmd run tauri:dev`.

### Kiểm tra mã nguồn

```powershell
npm.cmd run lint
npm.cmd run format
npm.cmd run test
npm.cmd run build
npm.cmd run rust:fmt
npm.cmd run rust:check
npm.cmd run rust:test
```

### Đóng gói Windows x64

```powershell
npm.cmd run tauri:build:windows
```

Sau khi build thành công:

- Tệp chạy: `src-tauri/target/x86_64-pc-windows-msvc/release/voicemorph-studio.exe`.
- Bộ cài: `src-tauri/target/x86_64-pc-windows-msvc/release/bundle/`.

## Công nghệ và cấu trúc

Ứng dụng sử dụng **Tauri 2 và Rust** cho backend, **React 19, TypeScript, Vite và Tailwind CSS 4** cho giao diện.

```text
src/                    Giao diện React
  components/           Thành phần giao diện dùng lại
  hooks/                Hook quản lý trạng thái và chức năng
  pages/                Các màn hình ứng dụng
  services/             Kết nối với lệnh Tauri
  styles/               Kiểu dáng giao diện
  types/                Kiểu dữ liệu TypeScript
src-tauri/src/          Backend Rust
  audio/                Xử lý luồng âm thanh
  effects/              Hiệu ứng DSP
  platform/             Tích hợp hệ điều hành
  presets/              Quản lý preset giọng
tests/                  Kiểm thử giao diện và chức năng
docs/                   Tài liệu sử dụng và kỹ thuật
```

## Tài liệu tham khảo

- [Cấu hình mic ảo trên Windows](docs/VIRTUAL_MIC_WINDOWS.md).
- [Thiết lập môi trường phát triển Windows](docs/SETUP_WINDOWS.md).
- [Kiến trúc ứng dụng](docs/ARCHITECTURE.md).
- [Báo cáo chất lượng âm thanh và giới hạn kiểm thử](docs/AUDIO_QUALITY_REPORT.md).
- [Huấn luyện và nhập giọng RVC gốc](docs/HUONG-DAN-RVC-GIONG-GOC.md).
- [Các quyết định kỹ thuật](docs/DECISIONS.md).
- [Tiến độ triển khai](docs/TASK_PROGRESS.md).
