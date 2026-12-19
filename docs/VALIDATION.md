# 已驗證範圍

## 本次開發環境

- Host：x86_64 Linux。
- Rust：rustc 1.100.1；Cargo 1.100.1。
- ARM64 Linux：GitHub hosted runner 原生 Rust／靜態檢查及 BRK signal-context 實驗通過；實體裝置與 Darwin SVC trap 未測。
- Android cross-build／APK／真機：未測試。
- 第三方 macOS executable、Apple frameworks、Roblox Studio：未測試、未執行。

## 通過的檢查

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
cargo build --workspace --release --locked
```

32 項測試通過：

- core：24（Mach-O 合成 thin／fat32／LC_MAIN 與畸形輸入、分頁計算、trap 分類、11 項 mock backend 測試、路徑映射、port 佇列）。
- protocol：2（編解碼與無效／截斷 frames）。
- CLI：3（doctor、參數／缺檔、inspect 成功不代表 run 可執行）。
- socket pair：1（Hello → BackendUnavailable）。
- daemon process：2（真實 socket、錯誤 request 後繼續服務、socket 權限、拒絕既有路徑與公開目錄）。

另實際啟動 gpu-host，使用 bunblox gpu-probe 連線，確認輸出：

```text
bunblox: handshake OK; Metal/Vulkan backend is not implemented
```

退出碼為預期的 1，表示後端不可用，不是 GPU 渲染成功。

## M1 fixtures 的主機端驗證

本輪使用 x86_64 Linux、LLVM／Clang／LLD 18.1.3；沒有 ARM64 執行環境。

```sh
python3 scripts/check-arm64-fixtures.py
cargo run -p bunblox --locked -- inspect target/m1-fixtures/traps.macho
# 預期 exit 1，且 stderr 包含 execution unavailable
cargo run -p bunblox --locked -- run target/m1-fixtures/traps.macho
```

- 自製 BSD getpid、Mach task self、BSD error 三個案例的完整指令 bytes 通過比對。
- 兩次從不同 object 路徑建置的產物逐 byte 相同；截斷與五個指令變異均被拒絕。
- 沒有 undefined symbols／外部 dylib；保留 linker 產生的 dyld metadata，非靜態 console 驗收。
- Mach-O 為 16,952 bytes、11 load commands、LC_MAIN file offset 728。
- LLVM 18.1.3 本機產物 SHA-256：
  `d2f9c62c166f80969865dd3ece3778e08528f82dcb2e58410000e3d0fb4cb29c`。
- 原始工具版本、命令與 disassembly 記錄於本機 `target/m1-fixtures/build.log`；
  CI job 已於雙架構執行並上傳 artifacts，見下方 CI 紀錄。
- 含空白的自訂輸出路徑通過；缺少組譯器時明確以 exit 2 拒絕。
- 新增兩項 Rust trap 測試：fixture x16 分類與 namespace 邊界，不表示 trap 已被攔截。

完整測試曾發現既有 daemon 測試的就緒競態：socket 路徑出現不保證 listener 已可連線。
`crates/gpu-host/tests/daemon.rs` 已改為等待實際連線成功；修正後 daemon 測試連續
40 輪通過，隨後完整 workspace 21 項測試與 fmt／clippy／debug、release build 通過。

這一階段尚未執行 ARM64 的 trap／register／flags 等驗收；後續 BRK-only 實測另列於下方。
Darwin SVC、threads／TLS 與 policy 拒絕仍未驗收；
參見 [M1 實驗規格](M1-ARM64.md)。本輪沒有啟動任何客體。

## M1 純資料 mock backend 驗證

本輪仍為 x86_64 Linux；新增 `trap_mock` 的 11 項 Rust 測試全部通過：

- BSD 成功／錯誤與 Mach 固定回傳，遍歷全部 16 種 NZCV 組合，完整比較 GPR／SP／PC／PSTATE。
- x8 不影響 x16 dispatch；未知 x16 明確拒絕，不使用 host syscall 作 fallback。
- 顯式 SVC／SVC 後 PC conventions、對齊、溢位與非溢位邊界、錯誤 instruction。
- 三個 fixture 的合成輸入／預期值，以及交錯呼叫的純資料狀態獨立性。

`cargo run -p bunblox-core --locked --example mock-traps` 已執行，合成紀錄位於
`target/m1-fixtures/mock-trace.log`，含三組 before／after 狀態與 `M1 MOCK ONLY` 標記。
這不是組合語言執行、原生 register capture／restore、thread／TLS 或 signal 測試。

本輪完整 workspace **32 項測試通過**，fmt／clippy／debug、release build 通過。
既有 LLVM fixtures 雙重建置／負面檢查再次通過，SHA-256 不變；`inspect` 通過，
`run` 仍按預期以 exit 1 拒絕執行。CI 的 mock example 亦已於雙架構通過。
M1 真機驗收與原生 trap backend 仍未完成。

## GitHub Actions 原生雙架構驗證

Repository：[BunnHack/BunBlox](https://github.com/BunnHack/BunBlox)（public）。
已驗證 run：[50445133603](https://github.com/BunnHack/BunBlox/actions/runs/50445133603)，
commit `df046e70089df25e52e4b011552e7efc86a1ec64`；四個 jobs 全部 success。

| Job | Runner | 結果 |
| --- | --- | --- |
| Rust / aarch64 | `ubuntu-24.04-arm` | fmt、clippy、32 項測試、mock example、release build 通過 |
| Rust / x86_64 | `ubuntu-24.04` | 同上 |
| Mach-O static checks / aarch64 | `ubuntu-24.04-arm` | 雙重建置、指令／負面檢查、inspect、run 拒絕通過 |
| Mach-O static checks / x86_64 | `ubuntu-24.04` | 同上 |

ARM64 log 確認 `uname -m = aarch64`、Rust host `aarch64-unknown-linux-gnu`、
Ubuntu 24.04.5 LTS、kernel `7.0.0-1020-azure`、4096-byte pages、Rust 1.100.1。
ARM64 fixture SHA-256 與上方本機值相同。
Artifacts：`rust-aarch64-evidence`、`rust-x86_64-evidence`、
`arm64-fixture-static-checks-aarch64`、`arm64-fixture-static-checks-x86_64`。

這次執行證明原生 ARM64 hosted runner 可跑現有 Rust 測試，不是 Mach-O guest 執行
或實體 Pi profile 的 ABI 驗收。Workflow 出現 checkout／upload-artifact v4 的
Node.js 20 deprecation warnings，但未影響本次成功結果。

## 原生 ARM64 BRK signal-context 實測

已驗證 run：[50447699232](https://github.com/BunnHack/BunBlox/actions/runs/50447699232)，
commit `d27de529b38cc940930687442c2e116a8c51db33`；五個 jobs 全部 success。
新增 `Native BRK signal-context / aarch64`，原有四個 Rust／Mach-O 靜態 jobs 亦通過。

- 自製 Linux ELF C／assembly，執行 BRK 而非 SVC，未載入 Mach-O 或放寬政策。
- Runner：Linux `7.0.0-1020-azure`、`aarch64`、4096-byte pages。
- Compiler：Ubuntu GCC `13.3.0-6ubuntu2~24.04.2`，保留 `-Wall -Wextra -Werror`。
- `-O0`、`-O2` 各重複三次，三組固定 mock replies 的 x0–x30／SP／PC／NZCV
  捕捉、context 修改及真正恢復後的快照均符合預期（合計 18 次 BRK 回復）。
- 原始 PC 指向 BRK，resume label 恰為 PC+4；這個觀察僅適用本次 BRK 實驗。
- BSD success：NZCV `0xf0000000` → `0xd0000000`；Mach：`0xb0000000` 不變；
  BSD error：`0xd0000000` → `0xf0000000`。x8 保留，dispatch 僅依 x16。
- 兩種 optimization 各執行 unknown x16／unexpected PC 負面案例，均 exit 2 且符合診斷。
- Artifact：`native-arm64-brk-signal-context`，含 `probe.log` 與兩個 probe binaries。
  本機下載位置：`target/ci-runs/50447699232/brk/probe.log`（不納入 Git）。

前次 run [50447404883](https://github.com/BunnHack/BunBlox/actions/runs/50447404883)
的 O0 實測通過，但 O2 編譯因 fortified `write` 返回值警告失敗；修正為明確儲存返回值，
未停用警告或移除 `-Werror`，再得到上述成功結果。

這證明有限的原生 BRK signal-context 回復，不是 Darwin SVC trap backend 或 M1 驗收。
非 NZCV 的 PSTATE bits 僅核對 context 內保留；SIMD／FP／SVE、TLS、並行 threads、
非同步／巢狀 signals、alternate stack、seccomp／Android policy 均未驗收。
`bunblox run` 保持 exit 1 拒絕客體執行；Rust workspace 不含新增 unsafe 或外部相依。

## 不可由此推導的結論

以上證明主機端原型、合成資料模型與有限的原生 BRK signal-context 回復可運作，不證明完整 Mach-O 驗證、
Darwin ABI 相容性、沙箱安全性、framework 相容性、Metal 正確性或 Studio 可執行。
GitHub Actions 的雙架構 Rust／靜態檢查已通過，但尚未測試宣告的最低 Rust 版本。
