# MT SDK — Headless Native MT4 & MT5 SDK (Linux & Windows)

**English** | [中文](README_ZH.md)

**Direct native protocol SDK for MetaTrader 4 & MetaTrader 5** — no `terminal64.exe`, no Wine, no remote desktop. Ship a single C ABI shared library (`mt_windows_amd64.dll` / `libmt_linux_amd64.so`) and call it from **Python, C#, Rust, C++, Go, Node.js, or Java**.

- **Website & API Keys**: [https://mtsdk.dev](https://mtsdk.dev)
- **Download Trial Binaries**: [GitHub Releases](https://github.com/Caedrin/mt5-sdk/releases/latest)

---

## Why MT SDK?

| Feature | MT SDK (Native C ABI) | Official `MetaTrader5` Python | Wine + `terminal64.exe` | Cloud Custody APIs |
| :--- | :--- | :--- | :--- | :--- |
| **Linux Native (No Wine)** | Yes | No (Windows only) | Heavy & fragile | Yes |
| **No Terminal Process** | Yes (headless) | No (requires GUI) | No (requires GUI) | Yes |
| **Zero-Password Privacy** | Password & session keys stay 100% local | Local | Local | Password uploaded to 3rd party |
| **Multi-Account Density** | Tens to hundreds per server | 1 terminal per account | High RAM/CPU overhead | Charged per account/month |
| **Languages Supported** | Python, C#, Rust, C++, Go, JS, Java | Python only | IPC wrapper needed | HTTP/WS |

---

## Key Capabilities

- **MT4 & MT5 Support**: Connects directly to live and demo broker access points with automatic node discovery and fastest-node probing.
- **Zero-Password Architecture**: Account passwords, password hashes, and post-auth stream encryption keys never leave your local process.
- **Real-Time Market Data**: Live tick streaming (`mt_stream_quotes_start`), symbol specifications (`mt_symbols`), and historical OHLCV bars (`mt_history_bars`).
- **Account & Portfolio State**: Real-time balance, equity, margin, open positions, pending orders, historical deals, and balance operations.
- **Drop-In Upgrade (Trial → Commercial)**: Trial and Commercial editions share the exact same library filenames (`mt_windows_amd64.dll` / `libmt_linux_amd64.so`) and identical read-only C ABI. Simply overwrite the binary when upgrading—zero code changes required.
  - **Trial Edition**: Full market data, account, positions, history, and order placement (`mt_place_market_order`, `mt_close_position`) with Trial limits—see the [mtsdk.dev](https://mtsdk.dev) dashboard for details.
  - **Commercial Edition**: Unrestricted local low-latency market order execution (`mt_place_market_order`) and position closing (`mt_close_position`).

---

## Quick Start (3 Minutes)

1. Download the latest trial archive (`mt-sdk-<version>-trial.zip`) from [Releases](https://github.com/Caedrin/mt5-sdk/releases/latest) and extract it (or place the `lib/` folder next to `examples/`).
2. Obtain a free Trial API key at [https://mtsdk.dev](https://mtsdk.dev).
3. Open any example under `examples/` and fill in the configuration block at the top (`MT_SERVER`, `MT_LOGIN`, `MT_PASSWORD`, `MT_API_KEY`; `MT_SYMBOL` defaults to `"BTCUSD"`):

| Language | Example | Run Command |
| :--- | :--- | :--- |
| **Python 3** | `examples/python/mt_trial_example.py` | `python examples/python/mt_trial_example.py` |
| **Go** | `examples/go/` | `cd examples/go && go run .` |
| **C# (.NET 8)** | `examples/csharp/` | `cd examples/csharp && dotnet run` |
| **Rust** | `examples/rust/` | `cd examples/rust && cargo run` |
| **C++ (C++17)** | `examples/cpp/` | `cd examples/cpp && cmake -B build && cmake --build build` |
| **Node.js (ESM)** | `examples/js/` | `cd examples/js && npm install && npm start` |

---

## Calling Convention

- Every C ABI function returns a newly allocated UTF-8 JSON C string (`char*`):
  - Success: `{"ok":true,"data":...}`
  - Error: `{"ok":false,"error":"..."}`
- **Memory Management**: Always free every non-NULL `char*` returned by the library using `mt_free(ptr)`.
- **Library Lifetime**: Keep the shared library loaded until process exit (do **not** call `FreeLibrary` / `dlclose` / `NativeLibrary.Free` before shutdown).

---

## Related Open-Source Project

Looking for a pure Go, open-source client that connects to MetaTrader 5 via WebTerminal?

- **[mt5api-go](https://github.com/Caedrin/mt5api-go)** (Apache-2.0) — An unofficial pure Go client for MT5 WebTerminal over WebSocket (no desktop terminal or DLL required). Choose `mt5api-go` if you want a pure Go module over WebTerminal; choose **MT SDK** (this repository) when you need native TCP protocol connections for both MT4 & MT5, lower latency, higher stability, or multi-language C ABI bindings.

---

## License

- All example code under `examples/` is licensed under the **MIT License**.
- Prebuilt native binaries distributed in GitHub Releases are **proprietary software**. See [LICENSE](LICENSE) for full terms.
