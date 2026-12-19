# BunBlox

**讓 macOS ARM64 Roblox Studio 在 Linux／Android 上執行的相容層研究專案。**

> **目前是不可執行客體的 Rust 原型，不是可用的 Roblox Studio 啟動器。**
> 尚未載入任何 macOS 程式、提供 AppKit／Foundation、執行 Metal shader，或產生 Android APK。
> 不包含 Apple／Roblox 軟體，也沒有 DRM、驗證、程式簽章或反作弊繞過功能。

## 目前已實作

| 模組 | 能做什麼 | 不能做什麼 |
| --- | --- | --- |
| `bunblox inspect` | 有界解析 thin ARM64／fat32 Mach-O header、load-command 邊界與 LC_MAIN | 不是 loader，不驗證所有 command 語義；不支援 arm64e、fat64 或 x86_64 |
| `bunblox doctor` | 顯示編譯目標與實作狀態 | 不探測 kernel／seccomp／GPU 能力 |
| `bunblox-core` | 分頁計算、詞法路徑映射、有限 Mach port 佇列、ARM64 x16 trap 分類與純資料 mock 回傳 | 沒有真正 mmap、檔案隔離、Mach rights／MIG 或 syscall dispatcher |
| `gpu-host` | 私有 Unix socket 與版本化握手 | 沒有 Vulkan／metal2vulkan、IOGPU、IOSurface 或畫面呈現 |
| `bunblox run` | 檢查輸入後明確回報缺少的執行元件，退出非零 | 不會執行客體 |

全 workspace 目前只使用 Rust 標準函式庫；沒有下載或連結參考專案。
另有獨立 [Linux ARM64 BRK signal-context 實驗](experiments/arm64-signal/README.md)
（C／assembly），CI 已驗證原生 register／NZCV 回復；不是 Darwin SVC 或 Mach-O 執行。

## 快速開始

需要 Rust 1.85+（目前原型；未來 metal2vulkan 整合可能提高版本要求）。
開發主機可為 x86_64 Linux；未來原生客體執行目標是 ARM64 Linux／Android。

```sh
cd BunBlox
cargo build --workspace --locked
cargo test --workspace --locked
cargo run -p bunblox -- doctor
cargo run -p bunblox -- inspect /path/to/RobloxStudio.app/Contents/MacOS/RobloxStudio
# 預期失敗：執行引擎尚未實作
cargo run -p bunblox -- run /path/to/guest-arm64-executable
```

輸入必須是執行檔路徑；目前不會解析 .app 的 Info.plist。檢查成功不代表能執行。
只使用你有權使用的未加密檔案；本專案不取得或修改第三方應用程式。

### 測試圖形橋接握手（非渲染測試）

```sh
cargo build --workspace --locked
runtime_dir="$(mktemp -d)"
chmod 700 "$runtime_dir"
./target/debug/gpu-host --socket "$runtime_dir/gpu.sock" &
gpu_pid=$!
# 等待 socket 建立，再執行 probe。
for i in $(seq 1 100); do
  [ -S "$runtime_dir/gpu.sock" ] && break
  sleep 0.05
done
./target/debug/bunblox gpu-probe "$runtime_dir/gpu.sock"
# 預期 exit 1：handshake OK; Metal/Vulkan backend is not implemented
kill "$gpu_pid"
wait "$gpu_pid" || true
rm -f "$runtime_dir/gpu.sock" # SIGTERM 可能留下 socket
rmdir "$runtime_dir"
```

不要把 daemon 暴露在共用目錄；這是診斷工具，不是安全沙箱。

## 架構與規劃

- [架構與可行性限制](docs/ARCHITECTURE.md)
- [開發路線圖與驗收條件](docs/ROADMAP.md)
- [M1 ARM64 測試規格與自製 fixtures](docs/M1-ARM64.md)
- [圖形協定 v1](docs/PROTOCOL.md)
- [本版驗證結果與未測範圍](docs/VALIDATION.md)
- [Android 移植規劃](platform/android/README.md)
- [參考版本與授權](THIRD_PARTY.md)
- [安全界線](SECURITY.md)

## 參考專案

- [Darling](https://github.com/darlinghq/darling)：Mach-O、Darwin／Mach 與 framework 相容架構。
- [metal2vulkan](https://github.com/steelbrain/metal2vulkan)：Metal AIR／API 到 Vulkan 的後端方向。
- [iDroid](https://github.com/tiann/iDroid)：Android 上 ARM64 客體與 kernel 相容層的設計參考；不是 macOS 支援證明。

BunBlox 與上述專案、Apple、Roblox 無隸屬或背書關係。
自己的原始碼採 GPL-3.0-or-later；見 [LICENSE](LICENSE)。未來納入第三方程式碼前需逐項檢查授權。
