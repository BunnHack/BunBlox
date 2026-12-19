# Android 平台規劃（尚未實作）

本目錄不是 Android app，也沒有 APK、JNI、NDK 或 emulator 支援。
目前原型只在開發主機測試，未 cross-build 或部署至 Android。

預計 target：aarch64-linux-android；最低 API level 必須在 Vulkan／kernel 實驗後決定。
需要 Android SDK、NDK 與對應 linker 設定；單獨 rustup target add 不會提供 linker 或 APK。

實作前必須驗證：

1. ARM64 CPU features、PAC／BTI 差異、客體需求與 Android executable-memory 政策。
2. 裝置實際 4 KiB／16 KiB page size；不可假設 kernel 版本就足夠。
3. app 既有 seccomp、通知與 broker 能力、SELinux、process／thread 限制。
4. Vulkan loader／features、external memory／sync、Surface／ANativeWindow；
   Turnip 只適用部分 Adreno，不是所有 Android GPU。
5. app-private prefix／socket 路徑、儲存空間、記憶體與背景程序限制。
6. Surface 重建、pause／resume、觸控與外接鍵盤／滑鼠、音訊與正式登入流程。

先實現 app-private diagnostic handshake，再用自製 guest fixture 驗證執行；
沒有真機測試前不得宣稱免 root 或支援特定 Android 版本。
