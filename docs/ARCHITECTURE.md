# BunBlox 架構

## 目標與目前界線

目標是在 ARM64 Linux／Android 執行合法取得、未加密、未修改的 macOS ARM64 客體程式。
第一個遠期應用目標為 Roblox Studio；目前沒有相容性或效能證據。約 15 MB 的核心大小、
零拷貝、原生速度與免 root 都只是待驗證目標，不是產品承諾。

```text
[未修改 ARM64 Mach-O + 合法可用的 macOS 框架]       ← 遠期
                  |
[Mach-O loader + dyld + Darwin ARM64 ABI 適配]    ← 尚未實作
                  |
[BSD 翻譯 / Mach IPC / VM / VFS / thread state]  ← 僅少量資料模型
                  |                        \
[ARM64 Linux / Android]          [IOGPU / IOSurface / 視窗橋接] ← 尚未實作
                                           |
                                     Unix socket
                                           |
                                      [gpu-host] ← 目前僅握手
                                           |
                        [metal2vulkan + Vulkan + 呈現後端] ← 尚未整合
```

## 為什麼 seccomp-unotify 不是完整解法

- Linux 不會直接 exec Mach-O；需要 loader、VM placement、stack／auxiliary data、dyld、
  TLS、Objective-C runtime、共享快取或替代框架、signals 與執行緒啟動協定。
- Darwin ARM64 慣用 x16 傳遞 trap number（BSD 正值、Mach 負值），Linux AArch64 用 x8。
  seccomp_data 公開 Linux syscall number、PC 與六個 syscall argument，不提供完整 x16／CPU 狀態。
  只有通知與回傳值也不足以重建 Darwin 所需的回傳暫存器與狀態旗標。
- SVC immediate 不會自動把 Linux 轉成 Darwin。必須對目標 kernel 做最小實驗，
  驗證 trap 進入、暫存器捕捉、回傳語義、signal 與執行緒競態。
- 選擇通知式 broker、受控的使用者空間 trap backend 或其他 ABI 適配方式前，
  必須先有自製、無權利限制的 ARM64 測試程式證明。此版本沒有安裝 seccomp filter。
- 支援通知的 kernel 也不代表 Android app 的既有 seccomp／SELinux 政策會允許需要的操作。

## 現有模組

### bunblox-core

- `macho`：解析薄型 little-endian ARM64 與 big-endian fat32。限制 architecture count、
  command count 與 command bytes；拒絕越界／重疊 slice 與不合法 command 長度。
  僅讀取摘要，未解析 segment、dylib dependencies、code signatures、fixups 或 dyld cache。
- `trap`：對已取得的 x16 數值分類；不是攔截器，不採用 x86 的 syscall class 編碼。
- `trap_mock`：純資料 GPR／SP／PC／PSTATE snapshot 與三個 fixture 的固定回傳。
  顯式區分 raw PC 在 SVC 或 SVC 後，驗證算術與 SVC word；不是 CPU emulator 或 capture／restore。
  無 host syscall dispatch、seccomp、TLS、SIMD／FP 或原生執行；見 [M1 契約](M1-ARM64.md)。
- `mach`：每個 PortSpace 最多 1024 ports、每 port 16 messages、每訊息 64 KiB。
  名稱不重用；沒有 send／receive rights、send-once、task namespace、dead-name notifications、
  OOL descriptors、MIG、排程或跨程序同步，不能拿來冒充 Mach ABI。
- `memory`：4 KiB／16 KiB 客體與 4／16／64 KiB 宿主的對齊計算。不是記憶體模擬。
  尤其 host page 比 guest page 大時，同一 host page 的子頁無法直接各自 mprotect；
  需要獨立設計 copy-on-write、guard pages、file offset、remap、權限與 JIT/W^X 語義。
- `vfs`：只將絕對 guest path 詞法映射到 prefix，拒絕 parent traversal。
  symlink、hardlink、mount、TOCTOU 都不被防護；實際 I/O 前需 dirfd-relative 安全解析、
  Linux openat2 的適當 resolve flags 或經審查的等價方式，並檢查 Android 的可用性。

### bunblox-protocol / gpu-host

v1 只有固定長度握手與 BackendUnavailable，不接受 pointer、shader、FD 或渲染命令。
未來應把不透明 handle、資源配額、生命週期、同步與協定版本分開設計。
Metal AIR→SPIR-V 只是圖形相容的一部分，還需要 Metal object ABI、IOKit user clients、
command buffers、IOSurface、外部記憶體／semaphore、WindowServer／CoreAnimation 相容與事件輸入。

## 平台與服務

- Linux：未來需選定 Wayland／X11 呈現後端、音訊、剪貼簿與鍵盤／滑鼠。
- Android：需 APK／NDK、Surface／ANativeWindow、觸控／輸入、生命週期、私有檔案目錄、
  kernel policy、GPU feature detection；詳見 Android 文件。
- Turnip／libadrenotools：僅是特定 Adreno 裝置的可選方向，不能當成通用 Vulkan 支援。
- WKWebView／OAuth：優先採宿主瀏覽器與平台正式登入流程；是否可替代取決於應用。
  不模擬登入成功、不截取憑證、不繞過服務提供者的驗證。尚未實作此橋接。
- Apple frameworks 不能假設可自由散布，且原始 framework 仍依賴大量系統服務。
  相容重實作與使用者自行提供檔案兩條方向，都需要法律及技術審查。

## 驗證原則

所有客體執行先由自製 Mach-O hello-world 開始，再做 Foundation、視窗、Metal 測試，
最後才評估 Studio。不得將檢查器通過、握手成功、upstream 宣稱或 SPIR-V validation
視為實際 Studio 相容性證明。遇到需要繞過加密、驗證或第三方保護的情況即停止該方向。
