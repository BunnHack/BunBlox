# M1：ARM64 ABI 實驗規格與 fixtures

狀態：**已有可重現的客體建置、靜態檢查、純資料 mock 與原生 ARM64 BRK signal-context 紀錄；尚無 Darwin SVC 攔截 backend。**
本文件不是 M1 驗收結果。不要對宿主直接執行這些 Mach-O，不要安裝或放寬宿主的
seccomp／SELinux 政策，也不要以 root 執行。只使用本 repository 自製的測試輸入。

## GitHub Actions 的原生 ARM64 CI

`.github/workflows/ci.yml` 對 x86_64（`ubuntu-24.04`）與 aarch64
（`ubuntu-24.04-arm`）各跑 Rust 與 Mach-O 靜態檢查，另有 ARM64 BRK signal-context
job，共五個 jobs。前四個核對 `uname -m`；BRK runner 以 Python `platform.machine()`
拒絕非 aarch64。ARM64 不以 x86_64 cross-build 或 QEMU 替代。
支援 push、pull request 與手動 `workflow_dispatch`；只要求唯讀 repository 權限。
Hosted runner 的可用性與 Actions 配額取決於帳號／方案，不會自動改成付費 runner。

Rust job 保存 host／page size／toolchain、完整測試輸出與合成 mock trace artifacts；
fixture job 保存 LLVM 版本、建置命令、disassembly 及拒絕執行的紀錄。
這可驗證 Rust 模型在 ARM64 userspace 上運作，但 runner 不是下述實體 Pi profile，
不會執行 Mach-O 或安裝 seccomp filter。新增的獨立 C／assembly 實驗只執行自製 ELF
中的 BRK，驗證 Linux signal-context capture／patch／resume，詳見下節。
因此即使 CI 全綠，也不能勾選下列 Darwin SVC 真機 ABI 驗收項目。

## 原生 BRK signal-context 實驗（已於 hosted ARM64 通過）

來源與重現步驟：[experiments/arm64-signal](../experiments/arm64-signal/README.md)。
這是 Rust workspace 之外的自製 Linux ELF C／assembly probe；Rust 的 std-only 與
`unsafe_code = "forbid"` 不變。使用一般使用者、Linux/glibc `ucontext_t` 與 SIGTRAP，
不安裝 filter、不執行 SVC、不變更政策、不載入 Mach-O。

`-O0`／`-O2` 各重複三次，檢查三種固定 mock 回傳的 x0–x30／SP／PC／NZCV；
先核對精確 BRK PC，再修改 context，並以恢復後的組合語言取得實際寄存器快照。
BSD case 驗證 carry 清除／設定及 N/Z/V 保留，Mach case 保留 x1 與 PSTATE。
未知 x16／不符合預期的自製 PC 由獨立程序測試，必須 exit 2；有 alarm 與外部超時。
原始紀錄、runner／compiler 及 run URL 見 [已驗證範圍](VALIDATION.md)。

限制：只量測 NZCV 的原生回復；其餘 PSTATE bits 僅核對 context 內的修改，未證明
硬體回復。沒有 SIMD／FP／SVE、TLS、並行／非同步／巢狀 signals 或 alternate stack
驗收，也不推論 Darwin SVC／seccomp 的 PC convention 或 Android 支援。這不是下方
Mach-O syscall fixture 的執行結果，M1 仍未完成。

## 參考測試機規格（待配置與實測）

第一個參考 profile 定為實體 Raspberry Pi 5、64-bit Ubuntu Server 24.04 LTS、
AArch64 userspace、4 KiB host pages。這是預定測試 profile，不表示已取得或驗證此硬體。
需在未受 container 包覆的一般使用者工作階段執行；記錄 Ubuntu 映像 SHA-256、
板子 revision、套件版本與**實際** kernel release，不能僅以「Ubuntu 24.04」識別環境。
第一份成功報告後才能固定經驗證的 kernel package／映像版本。

Kernel 設定需蒐集並核對：

```text
CONFIG_ARM64=y
CONFIG_MMU=y
CONFIG_ARM64_4K_PAGES=y
CONFIG_SECCOMP=y
CONFIG_SECCOMP_FILTER=y
CONFIG_PROC_FS=y
CONFIG_IKCONFIG=y                 # 或供應商提供匹配的 /boot/config-$(uname -r)
CONFIG_IKCONFIG_PROC=y            # 若以 /proc/config.gz 蒐集
```

這些設定是候選前提，不等於 backend 可用；實際通知、完整暫存器存取與回傳機制
仍需獨立設計及實測。16 KiB／64 KiB host page、Android、VM／QEMU 各自另列 profile，
不能拿來代替這份實體 ARM64 驗收。不得為實驗停用裝置既有安全政策。

每份原始報告至少附上以下唯讀診斷輸出（檢查是否包含個人資訊再分享）：

```sh
uname -a
uname -m
getconf PAGESIZE
cat /etc/os-release
cat /proc/self/status
cat /proc/sys/kernel/seccomp/actions_avail
rustc -Vv
cargo -V
clang-18 --version
ld64.lld-18 --version
```

另附 kernel config、image checksum、套件清單、BunBlox revision／未提交差異、完整
fixture build log 與 SHA-256。缺少 config 或能力探測受政策拒絕時記錄原因，不推定支援。
`bunblox doctor` 目前只報 build target，**不會做這些探測**。

## 自製 ARM64 Mach-O fixtures

來源：[`fixtures/arm64/traps.s`](../fixtures/arm64/traps.s)，GPL-3.0-or-later，
不含 Apple SDK、Roblox 或其他參考專案程式碼。工具需求為 Python 3.8+ 與 LLVM 18：

```sh
# Ubuntu 24.04 開發主機的可選工具安裝步驟；不是 runtime 相依
sudo apt-get install python3 clang-18 lld-18 llvm-18
python3 scripts/check-arm64-fixtures.py
cargo run -p bunblox --locked -- inspect target/m1-fixtures/traps.macho
# 預期 exit 1：execution unavailable
cargo run -p bunblox --locked -- run target/m1-fixtures/traps.macho
```

可用 `CLANG`、`LD64_LLD`、`LLVM_OBJDUMP`、`LLVM_NM` 覆寫工具路徑；用
`--out-dir <directory>` 指定輸出目錄。覆寫版本後必須記錄版本與產物雜湊，不假設跨版本
雜湊不變。Rust workspace 仍只用標準函式庫，LLVM／Python 僅用於此開發驗證。

腳本不執行客體；它會：

1. 從不同 object 路徑組譯並連結兩次，要求輸出逐 byte 相同。
2. 檢查 Mach-O target、load-command 邊界、唯一 `__TEXT,__text` 與 `LC_MAIN`。
3. 對完整 104-byte code section 比對獨立列出的 A64 instruction encodings，涵蓋
   x8／x16、NZCV、`svc #0x80` 與 `brk`；對截斷與五個指令變異做拒絕測試。
4. 拒絕外部 dylib dependency、undefined symbols 與非預期的簽章／加密／UUID commands。
5. 將工具版本、命令、disassembly、load commands、結果與 SHA-256 寫入
   `target/m1-fixtures/build.log`。這不是一般用途的 Mach-O 安全驗證器。

產物沒有外部函式庫或 framework 呼叫，但 LLVM 18 linker 仍產生 `LC_LOAD_DYLINKER`
（`/usr/lib/dyld`）及 dyld metadata；**不是已驗證的靜態 console executable**。
不刪除或繞過任何保護資料；建置時不加入簽章，輸入全為自製原始碼。
將來的受控 harness 要以 symbols 選取測試 entry，不能宣稱一般 dyld 啟動已通過。
預設 `_start` 只停在 `brk #0xb00`，不會進入 syscall case。

## Fixture 測試契約（尚未執行）

| Entry symbol | SVC 前 x0 / x1 | Linux x8 | Darwin x16 | SVC 前 NZCV | SVC 後停止點 |
| --- | --- | --- | --- | --- | --- |
| `_bsd_getpid` | `0x100` / `0x101` | 172 | 20（BSD getpid） | 0 | `brk #0xb01` |
| `_mach_task_self` | `0x200` / `0x201` | 174 | -28（Mach task self） | `0x20000000` | `brk #0xb02` |
| `_bsd_error` | `0x300` / `0x301` | 172 | `0x7fff`（測試用 unsupported） | 0 | `brk #0xb03` |

三個 case 均使用 `svc #0x80`；x8 刻意與 x16 不同。不能把 Linux syscall 的結果當作
Darwin 相容性通過。`_bsd_error` 的 errno 由未來測試 backend 明確選定，不聲稱 Darwin
kernel 對此 number 的行為。目前 `trap_mock` 僅回傳下列固定 mock 值，不代理真實 host syscall。

未來 harness 必須在 `_..._trap` 捕捉並記錄 **x0–x30、SP、PC 與 PSTATE/NZCV**，
另將 backend 提供的 raw trap PC、正規化 SVC PC 與 resume PC 分開；不可假設 kernel
交付的 PC 一定指向 SVC。resume PC 應對應 `_..._after`，避免重複執行 SVC。
用 harness 初始化其餘 registers 為已知 sentinel，再比對未宣告修改的完整狀態。
BSD 成功測試要驗證 carry 清除，BSD error 測試要驗證 carry 設定與 errno 回傳；Mach
結果獨立驗證，不套用 BSD carry/errno 規則。以下已固定純資料 mock 回傳契約；它不證明
原生 flags 可正確回傳。另有 BRK-only 原生 capture／restore 實驗，但沒有實作 SVC backend。

## 純資料 mock backend（不是原生攔截器）

實作於 `crates/bunblox-core/src/trap_mock.rs`，不依賴 LLVM、不使用 unsafe，也不安裝
seccomp filter、讀寫客體記憶體或觸發 host syscall。呼叫者提供合成的 `Arm64State`
（x0–x30、SP、PC、PSTATE）與 SVC instruction word，再由 `MockCapture::new` 做有限驗證。
不含 SIMD／FP、TLS、signals 或 kernel signal-frame layout，不能當成完整 CPU context。

固定契約（僅為測試值，PID／port 不代表宿主資源或有效 Mach rights）：

| x16 | 回傳 x0 | 回傳 x1 | PSTATE carry（bit 29） |
| --- | --- | --- | --- |
| 20 | `0x4242` | 0 | 清除 |
| -28 | `0x1234` | 保留 | 保留全部 PSTATE |
| `0x7fff` | 78（選定的 Darwin ENOSYS 測試值） | 保留 | 設定 |

其餘 x16 一律回傳 typed `UnsupportedTrap`，即使 x8 符合某個 fixture 也不例外；
x8 從不參與 dispatch。除表中宣告修改的 registers、carry 及 resume PC 外，
其餘 GPR、SP 與 PSTATE bits 保留。PSTATE 中非 carry bits 只是 opaque data，
不表示可安全直接套回真機。函式不修改輸入狀態；結果存於新的 before／after trace。

`PcConvention::AtSvc` 將 raw PC 當作 SVC 位址並計算 `PC + 4`；`AfterSvc` 將
raw PC 當作 resume PC，以 `PC - 4` 記錄 SVC 位址。必須顯式選擇，不猜測 kernel
行為。拒絕未對齊 PC、加減溢位與非 `svc #0x80` word。這些只是算術與編碼檢查，
沒有驗證位址映射、SP alignment、EL0 狀態或該處記憶體真的包含這個指令。
`MockCapture` 消耗後產生 trace，不代表能防止原生重複 trap 或 replay。

可在任何 Rust 支援的開發主機執行合成示範：

```sh
cargo test -p bunblox-core --locked trap_mock
cargo run -p bunblox-core --locked --example mock-traps
# 如需保存 mock 紀錄（不是 ARM64 原始實測）：
mkdir -p target/m1-fixtures
cargo run -p bunblox-core --locked --example mock-traps > target/m1-fixtures/mock-trace.log
```

示範輸出三組完整 GPR／SP／PC／PSTATE before／after，並標記 `M1 MOCK ONLY`。
PC 使用合成位址，不是 Mach-O linked addresses；它不載入 fixtures 或執行組合語言。
測試涵蓋三組 fixture 合成狀態、16 種 NZCV 組合、x8／x16 分離、未知 number、
PC conventions／邊界／溢位、錯誤 instruction 及互不共享狀態的交錯呼叫。
交錯呼叫不是 threads／TLS 的原生測試；真機驗收核取欄仍維持未完成。

## 尚待真機的驗收矩陣

- [ ] 三個 fixtures 的 trap 入口／完整 registers／flags／resume PC 原始紀錄。
- [ ] Host syscall 與 guest trap 的分離；x8 不能誤導 dispatcher。
- [ ] 第二條 thread 的獨立 register state、TLS 與並行回傳。
- [ ] Trap 前／期間／後 signal delivery 與 restart，無重複／遺失回傳。
- [ ] 超時、broker 結束及 blocked thread 的 deadlock／清理測試。
- [ ] 缺少 seccomp 能力、既有 filter 拒絕、Android policy 不相容時明確失敗；不放寬政策。

在這些條件完成前，M1 在 roadmap 中保持未完成；`bunblox run` 繼續非零拒絕執行。
