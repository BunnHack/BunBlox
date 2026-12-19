# gpu-host diagnostic protocol v1

Unix stream socket；所有 integer 使用 little-endian。固定 8 bytes：

| Offset | Bytes | Field |
| --- | --- | --- |
| 0 | 4 | ASCII BBLX |
| 4 | 2 | version = 1 |
| 6 | 2 | message kind |

- 1 = Hello（client → server）
- 2 = BackendUnavailable（server → client）

每次連線只交換一次握手後由 server 關閉。未知 magic、version、kind、截斷訊息或
非 Hello request 被拒絕。server 讀寫各有 2 秒 timeout；CLI 各有 3 秒 timeout。
目前 server 是 sequential，不提供多租戶可用性保證。

BackendUnavailable 不代表連線失敗：表示握手完成但完全沒有渲染後端。
CLI 因為要求的 GPU 能力不存在而退出 1；不可把它當成渲染成功。

socket 必須位於絕對路徑的私有目錄，server 拒絕其他群組／使用者權限、拒絕既有 socket
路徑，不會自動 unlink。socket 設為 0600。這些檢查不是完整 peer authentication，
不檢查所有 ancestor／所有權，也不能解決惡意同 UID process 或 directory race。
用 mktemp 建立自己的 0700 directory；正式版需加 peer credential 檢查與平台安全審查。

未來的 GPU resource protocol 必須另行版本化，不能傳裸 guest pointer，並需
FD 數量／大小上限、opaque handles、同步／取消、資源回收與 driver 錯誤處理。
v1 未定義任何 shader translation、zero-copy、dma-buf、external memory 或 OAuth 訊息。
