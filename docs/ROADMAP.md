# 路線圖

核取記號代表這個 repository 已有的功能，不代表平台相容性。

## M0：非執行型原型（本版）

- [x] 零外部相依的 Rust workspace、CLI 與明確的未支援錯誤。
- [x] ARM64 thin／fat32 Mach-O metadata inspector，合成輸入與畸形輸入測試。
- [x] page arithmetic、lexical VFS、bounded port queue、trap 分類模型。
- [x] Unix socket 診斷握手，明確回覆 backend unavailable。
- [x] 架構、授權、Android 規劃與 CI workflow。

## M1：ARM64 ABI 可行性實驗

- [ ] 定義可重現的 ARM64 Linux 測試機與 kernel 配置。
- [x] 自製、可自由散布的 Mach-O syscall fixtures；不使用第三方應用作最初測試。
- [ ] 驗證 trap 捕捉與完整 register／flags 回傳，避免 seccomp x8／Darwin x16 混淆。
- [ ] 記錄 threads、signals、TLS、host syscalls 分離與 deadlock 的實測結果。
- [ ] 對 seccomp／Android policy 不滿足需求的環境清楚拒絕。

驗收：能在真 ARM64 Linux 上重現 fixture 的預期結果，並提供原始測試紀錄。

進度：自製 fixtures、LLVM 18 雙重建置／指令靜態檢查與純資料固定回傳 mock backend
已加入；原生 ARM64 CI 已通過 Rust、靜態檢查及獨立 BRK signal-context 實驗，
含 x0–x30／SP／PC／NZCV 捕捉與回復、未知 x16／非預期 PC 的拒絕。
參考測試機規格、register／flags 契約與未測矩陣見 [M1 實驗規格](M1-ARM64.md)。
尚無 Darwin SVC／Mach-O 客體執行紀錄；BRK 通過不代表 M1 驗收通過。

## M2：最小客體執行

- [ ] Mach-O segments、protections、stack、LC_MAIN／thread entry 與 address reservation。
- [ ] BSD errno／return ABI 與最小 I/O；正式 guest-memory validation。
- [ ] Mach task／thread／ports／rights 與必需的 MIG。
- [ ] 4 KiB／16 KiB host／guest 組合的 VM、signals、W^X 驗證。
- [ ] 安全 prefix I/O 與資源限制。

驗收：僅自製、靜態且無 framework 依賴的 ARM64 console 程式實際執行。

## M3：Framework／GUI

- [ ] dyld、ObjC runtime、Foundation 與相關服務；逐項建立相容性測試。
- [ ] AppKit／CoreAnimation／視窗與輸入事件橋接。
- [ ] 正式登入與宿主瀏覽器橋接的可行性評估。

驗收：自製最小 GUI 與 Foundation 測試；不承諾任意 macOS app。

## M4：圖形

- [ ] 固定 metal2vulkan revision、確認 API／授權／Vulkan requirements。
- [ ] 真正 Vulkan adapter、資源與同步協定、typed unsupported-feature errors。
- [ ] IOGPU／IOSurface／Metal ABI 與 display backend。
- [ ] Linux、Android 真機 shader／render readback 對照測試。
- [ ] 裝置特定 Turnip／libadrenotools 的可選實驗，保留系統 driver 路徑。

驗收：自製 Metal triangle 與可核對的像素輸出；零拷貝必須另有量測。

## M5：Android 與應用評估

- [ ] NDK cross-build、APK shell、Surface、permissions、生命週期。
- [ ] 真機 kernel／seccomp／GPU／page-size 能力矩陣。
- [ ] 合法取得 Studio 的依賴盤點、啟動阻擋清單與版本化測試紀錄。
- [ ] 不涉及保護繞過的相容性工作；登入、編輯、儲存、渲染分別驗收。

驗收：特定版本 Studio 在具名 ARM64 Linux／Android 裝置上的可重現結果，
而非泛稱「支援 Studio」。目前尚未進入這個里程碑。
