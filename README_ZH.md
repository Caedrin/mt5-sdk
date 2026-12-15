# MT SDK — 跨平台免终端原生 MT4 & MT5 SDK（Linux & Windows）

[English](README.md) | **中文**

**直连 MetaTrader 4 & MetaTrader 5 券商节点的原生协议 SDK** —— 无需 `terminal64.exe`、无需 Wine、无需图形桌面。提供统一的 C ABI 动态库（`mt_windows_amd64.dll` / `libmt_linux_amd64.so`），支持 **Python、C#、Rust、C++、Go、Node.js、Java** 直接调用。

- **官网与授权密钥**：[https://mtsdk.dev](https://mtsdk.dev)
- **下载试用版动态库**：[GitHub Releases](https://github.com/Caedrin/mt5-sdk/releases/latest)

---

## 核心优势对比

| 维度 | MT SDK（原生 C ABI） | 官方 `MetaTrader5` Python 包 | Wine + `terminal64.exe` | 托管型云端 API |
| :--- | :--- | :--- | :--- | :--- |
| **Linux 原生免 Wine** | 支持 | 不支持（仅 Windows） | 资源占用大、易崩溃 | 支持 |
| **免终端进程** | 是（纯无头直连） | 否（强依赖桌面终端） | 否（强依赖桌面终端） | 是 |
| **零密码隐私保护** | 密码与会话密钥 100% 留本地 | 本地 | 本地 | 需上传账号密码至第三方 |
| **单机多账户并发** | 单机轻松数十至数百账户 | 每账户一个终端进程 | 高内存/CPU 开销 | 按账户高额月费 |
| **开发语言** | Python / C# / Rust / C++ / Go / JS / Java | 仅 Python | 需自建 IPC 桥接 | HTTP / WS |

---

## 功能特性

- **同时支持 MT4 与 MT5**：支持自动节点发现、最快节点测速与直连实盘/模拟券商节点。
- **零密码安全架构**：交易账号密码、密码哈希及会话加密密钥全程留在客户本地进程，绝不上传。
- **实时行情与历史数据**：支持实时逐笔报价订阅（`mt_stream_quotes_start`）、全品种规格（`mt_symbols`）与历史 K 线查询（`mt_history_bars`）。
- **账户与持仓同步**：支持账户余额、净值、保证金、实时持仓、挂单、历史成交与出入金记录查询。
- **试用版无缝升级正式版**：试用版与正式版库文件名完全一致（`mt_windows_amd64.dll` / `libmt_linux_amd64.so`），只读接口 100% 兼容，升级正式版只需直接覆盖动态库文件，无需改动已有代码。
  - **试用版（Trial）**：包含完整行情、账户、持仓、历史查询及交易下单功能（`mt_place_market_order`、`mt_close_position`），试用版有下单限制，具体请在 [mtsdk.dev](https://mtsdk.dev) 官网控制台查看。
  - **正式版（Commercial）**：提供无限制本地低延迟市价开仓（`mt_place_market_order`）与平仓（`mt_close_position`）接口。

---

## 3 分钟快速上手

1. 前往 [Releases](https://github.com/Caedrin/mt5-sdk/releases/latest) 下载最新版试用包（`mt-sdk-<version>-trial.zip`）并解压（或将 `lib/` 目录放到 `examples/` 同级）。
2. 前往 [https://mtsdk.dev](https://mtsdk.dev) 获取试用版 API Key。
3. 打开 `examples/` 下任意语言示例，在顶部填入 `MT_SERVER`、`MT_LOGIN`、`MT_PASSWORD` 和 `MT_API_KEY`（`MT_SYMBOL` 默认为 `"BTCUSD"`）：

| 语言 | 示例目录 | 运行命令 |
| :--- | :--- | :--- |
| **Python 3** | `examples/python/mt_trial_example.py` | `python examples/python/mt_trial_example.py` |
| **Go** | `examples/go/` | `cd examples/go && go run .` |
| **C#（.NET 8）** | `examples/csharp/` | `cd examples/csharp && dotnet run` |
| **Rust** | `examples/rust/` | `cd examples/rust && cargo run` |
| **C++（C++17）** | `examples/cpp/` | `cd examples/cpp && cmake -B build && cmake --build build` |
| **Node.js（ESM）** | `examples/js/` | `cd examples/js && npm install && npm start` |

---

## 调用约定

- 所有接口统一返回新分配的 UTF-8 JSON C 字符串（`char*`）：
  - 成功：`{"ok":true,"data":...}`
  - 失败：`{"ok":false,"error":"..."}`
- **内存释放**：每次返回的非空 `char*` 使用完毕后**必须**调用 `mt_free(ptr)` 释放。
- **动态库生命周期**：进程退出前**不要**显式调用 `FreeLibrary` / `dlclose` / `NativeLibrary.Free` 卸载动态库。

---

## 相关开源项目

如果你正在寻找基于 Go 语言的开源 MT5 WebTerminal 客户端：

- **[mt5api-go](https://github.com/Caedrin/mt5api-go)**（Apache-2.0 协议）—— 非官方纯 Go 实现的 MetaTrader 5 WebTerminal 客户端，通过 WebSocket 连接，无需桌面终端或动态库。如果你只需要纯 Go 模块通过 WebTerminal 接入 MT5，可以选用 `mt5api-go`；如果你需要原生 TCP 协议直连、同时支持 MT4 与 MT5、更低延迟与更高连接稳定性，或多语言 C ABI 绑定，推荐使用本仓库的 **MT SDK**。

---

## 许可协议

- `examples/` 目录下的所有示例代码采用 **MIT 协议** 开源。
- GitHub Releases 中发布的预编译动态库（`.dll` / `.so`）为 **专有商业软件**，详见 [LICENSE](LICENSE)。
