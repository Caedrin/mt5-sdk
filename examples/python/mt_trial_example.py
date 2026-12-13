"""
MT Trial SDK - Python (ctypes) Example
Supports Windows (mt_windows_amd64.dll) and Linux (libmt_linux_amd64.so).
"""

import ctypes
import json
import platform
import time
from pathlib import Path

# ======================== Configuration (Fill in before running) ========================
MT_SERVER = ""        # Broker server name (leave empty if using MT_FIXED_ADDR)
MT_FIXED_ADDR = ""    # Optional fixed node "host:port" (bypasses node discovery)
MT_LOGIN = 0          # Trading account login ID (integer)
MT_PASSWORD = ""      # Trading account password
MT_API_KEY = ""       # Authorization service API key
MT_SYMBOL = "BTCUSD"  # Symbol name for historical bars and live quotes (e.g. "BTCUSD")
# ========================================================================================


class MTTrialClient:
    def __init__(self, lib_path: str | None = None):
        if lib_path is None:
            fname = (
                "mt_windows_amd64.dll"
                if platform.system() == "Windows"
                else "libmt_linux_amd64.so"
            )
            base = Path(__file__).resolve().parent
            found = None
            for d in (base, *base.parents[:5]):
                for cand in (d / "lib" / fname, d / fname):
                    if cand.exists():
                        found = cand
                        break
                if found is not None:
                    break
            lib_path = str(found if found is not None else (base / fname))

        self.lib = ctypes.CDLL(lib_path)
        self._bind_signatures()
        self.handle: int | None = None

    def _bind_signatures(self) -> None:
        c_vp = ctypes.c_void_p
        c_cp = ctypes.c_char_p
        c_ll = ctypes.c_longlong
        c_i = ctypes.c_int

        self.lib.mt_free.argtypes = [c_vp]
        self.lib.mt_free.restype = None

        self.lib.mt_version.argtypes = []
        self.lib.mt_version.restype = c_vp

        for fn in ("mt_search_brokers", "mt_discover_nodes", "mt_select_fastest_node", "mt_new_client"):
            f = getattr(self.lib, fn)
            f.argtypes = [c_cp]
            f.restype = c_vp

        for fn in ("mt_connect", "mt_account", "mt_positions_fresh", "mt_refresh_symbols", "mt_refresh_server_clock"):
            f = getattr(self.lib, fn)
            f.argtypes = [c_ll, c_i]
            f.restype = c_vp

        for fn in ("mt_close", "mt_client_info", "mt_server_clock", "mt_symbols", "mt_watch_account_start"):
            f = getattr(self.lib, fn)
            f.argtypes = [c_ll]
            f.restype = c_vp

        for fn in ("mt_symbol", "mt_history_bars", "mt_deals", "mt_history_orders", "mt_stream_quotes_start", "mt_watch_deals_start"):
            f = getattr(self.lib, fn)
            f.argtypes = [c_ll, c_cp]
            f.restype = c_vp

        self.lib.mt_sub_poll.argtypes = [c_ll, c_i]
        self.lib.mt_sub_poll.restype = c_vp

        self.lib.mt_sub_stop.argtypes = [c_ll]
        self.lib.mt_sub_stop.restype = c_vp

    def _take(self, ptr: int):
        if not ptr:
            raise RuntimeError("MT SDK returned NULL pointer")
        try:
            raw = ctypes.string_at(ptr).decode("utf-8")
        finally:
            self.lib.mt_free(ptr)
        env = json.loads(raw)
        if not env.get("ok"):
            raise RuntimeError(env.get("error", "unknown MT SDK error"))
        return env.get("data")

    def version(self) -> dict:
        return self._take(self.lib.mt_version())

    def discover_nodes(self, server_name: str, api_key: str = "") -> list[str]:
        req = json.dumps({
            "server_name": server_name,
            "api_key": api_key,
            "timeout_ms": 15000,
        }).encode("utf-8")
        return self._take(self.lib.mt_discover_nodes(req))

    def create(self, cfg: dict) -> dict:
        data = self._take(self.lib.mt_new_client(json.dumps(cfg).encode("utf-8")))
        self.handle = int(data["handle"])
        return data

    def connect(self, timeout_ms: int = 30000) -> dict:
        return self._take(self.lib.mt_connect(self.handle, timeout_ms))

    def client_info(self) -> dict:
        return self._take(self.lib.mt_client_info(self.handle))

    def server_clock(self) -> dict:
        return self._take(self.lib.mt_server_clock(self.handle))

    def account(self, timeout_ms: int = 10000) -> dict:
        return self._take(self.lib.mt_account(self.handle, timeout_ms))

    def positions_fresh(self, timeout_ms: int = 10000) -> list[dict]:
        return self._take(self.lib.mt_positions_fresh(self.handle, timeout_ms))

    def symbols(self) -> list[dict]:
        return self._take(self.lib.mt_symbols(self.handle))

    def history_bars(self, symbol: str, timeframe: str, from_unix: int, to_unix: int, timeout_ms: int = 30000) -> list[dict]:
        req = json.dumps({
            "symbol": symbol,
            "timeframe": timeframe,
            "from_unix": from_unix,
            "to_unix": to_unix,
            "timeout_ms": timeout_ms,
        }).encode("utf-8")
        return self._take(self.lib.mt_history_bars(self.handle, req))

    def deals(self, from_unix: int, to_unix: int, timeout_ms: int = 30000) -> list[dict]:
        req = json.dumps({
            "from_unix": from_unix,
            "to_unix": to_unix,
            "timeout_ms": timeout_ms,
        }).encode("utf-8")
        return self._take(self.lib.mt_deals(self.handle, req))

    def stream_quotes_start(self, symbols: list[str]) -> int:
        req = json.dumps({"symbols": symbols}).encode("utf-8")
        data = self._take(self.lib.mt_stream_quotes_start(self.handle, req))
        return int(data["sub_id"])

    def sub_poll(self, sub_id: int, timeout_ms: int = 2000) -> dict:
        return self._take(self.lib.mt_sub_poll(sub_id, timeout_ms))

    def sub_stop(self, sub_id: int) -> dict:
        return self._take(self.lib.mt_sub_stop(sub_id))

    def close(self) -> None:
        if self.handle is not None:
            try:
                self._take(self.lib.mt_close(self.handle))
            finally:
                self.handle = None


def main() -> None:
    if (not MT_SERVER and not MT_FIXED_ADDR) or not MT_LOGIN or not MT_PASSWORD or not MT_API_KEY:
        raise SystemExit(
            "Please fill in MT_SERVER (or MT_FIXED_ADDR), MT_LOGIN, MT_PASSWORD, and MT_API_KEY at the top of this script."
        )

    cli = MTTrialClient()
    print("[1] Version:", cli.version())

    if not MT_FIXED_ADDR:
        nodes = cli.discover_nodes(MT_SERVER, MT_API_KEY)
        print(f"[2] Discovered {len(nodes)} nodes for {MT_SERVER}: {nodes[:3]}")

    created = cli.create({
        "fixed_address": MT_FIXED_ADDR,
        "server_name": MT_SERVER,
        "login": MT_LOGIN,
        "password": MT_PASSWORD,
        "api_key": MT_API_KEY,
        "connect_timeout_ms": 30000,
        "request_timeout_ms": 15000,
    })
    print("[3] Client created:", created)

    try:
        conn = cli.connect(30000)
        print("[4] Connected:", conn)

        info = cli.client_info()
        print("[5] Server clock:", info.get("server_clock"))

        acct = cli.account()
        print(
            f"[6] Account: Login={acct.get('login')} Balance={acct.get('balance')} "
            f"{acct.get('currency')} Equity={acct.get('equity')} Synced={acct.get('synced')}"
        )

        syms = cli.symbols()
        print(f"[7] Cached symbols: {len(syms)}")

        if MT_SYMBOL:
            now = int(time.time())
            bars = cli.history_bars(MT_SYMBOL, "H1", now - 24 * 3600, now)
            print(f"[8] {MT_SYMBOL} H1 bars (last 24h): {len(bars)}")

            # Stream up to 3 live quote ticks, then stop
            sub_id = cli.stream_quotes_start([MT_SYMBOL])
            try:
                got = 0
                for _ in range(5):
                    ev = cli.sub_poll(sub_id, 2000)
                    if ev.get("event") == "quote":
                        q = ev["payload"]
                        print(f"[9] Tick {q.get('symbol')}: bid={q.get('bid')} ask={q.get('ask')}")
                        got += 1
                        if got >= 3:
                            break
            finally:
                cli.sub_stop(sub_id)
    finally:
        cli.close()
        print("[10] Closed cleanly.")


if __name__ == "__main__":
    main()
