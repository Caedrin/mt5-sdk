import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import koffi from "koffi";

// ======================== Configuration (Fill in before running) ========================
const MT_SERVER = "";        // Broker server name (leave empty if using MT_FIXED_ADDR)
const MT_FIXED_ADDR = "";    // Optional fixed node "host:port" (bypasses node discovery)
const MT_LOGIN = 0;          // Trading account login ID
const MT_PASSWORD = "";      // Trading account password
const MT_API_KEY = "";       // Authorization service API key
const MT_SYMBOL = "BTCUSD";  // Symbol name for historical bars, live quotes, and optional demo trade
const ENABLE_DEMO_TRADE = false; // Set true ONLY on a demo account to test market open + close (0.01 lot)
// ========================================================================================

function resolveLibraryPath() {
  const fname = process.platform === "win32" ? "mt_windows_amd64.dll" : "libmt_linux_amd64.so";
  let dir = path.dirname(fileURLToPath(import.meta.url));
  for (let depth = 0; depth < 6; depth++) {
    const p1 = path.join(dir, "lib", fname);
    if (fs.existsSync(p1)) return p1;
    const p2 = path.join(dir, fname);
    if (fs.existsSync(p2)) return p2;
    const parent = path.dirname(dir);
    if (parent === dir) break;
    dir = parent;
  }
  throw new Error(`Could not locate lib/${fname}`);
}

class MtTrialClient {
  constructor(libPath = resolveLibraryPath()) {
    this.lib = koffi.load(libPath);
    this.mt_free = this.lib.func("void mt_free(void *ptr)");
    this.mt_version = this.lib.func("void *mt_version()");
    this.mt_discover_nodes = this.lib.func("void *mt_discover_nodes(const char *req)");
    this.mt_new_client = this.lib.func("void *mt_new_client(const char *cfg)");
    this.mt_connect = this.lib.func("void *mt_connect(int64 handle, int timeoutMs)");
    this.mt_close = this.lib.func("void *mt_close(int64 handle)");
    this.mt_client_info = this.lib.func("void *mt_client_info(int64 handle)");
    this.mt_account = this.lib.func("void *mt_account(int64 handle, int timeoutMs)");
    this.mt_symbols = this.lib.func("void *mt_symbols(int64 handle)");
    this.mt_history_bars = this.lib.func("void *mt_history_bars(int64 handle, const char *req)");
    this.mt_stream_quotes_start = this.lib.func("void *mt_stream_quotes_start(int64 handle, const char *req)");
    this.mt_sub_poll = this.lib.func("void *mt_sub_poll(int64 subId, int timeoutMs)");
    this.mt_sub_stop = this.lib.func("void *mt_sub_stop(int64 subId)");
    this.mt_place_market_order = this.lib.func("void *mt_place_market_order(int64 handle, const char *req)");
    this.mt_close_position = this.lib.func("void *mt_close_position(int64 handle, const char *req)");
    this.mt_place_order = this.lib.func("void *mt_place_order(int64 handle, const char *req)");
    this.mt_modify_order = this.lib.func("void *mt_modify_order(int64 handle, const char *req)");
    this.mt_cancel_order = this.lib.func("void *mt_cancel_order(int64 handle, const char *req)");
    this.mt_modify_position_sltp = this.lib.func("void *mt_modify_position_sltp(int64 handle, const char *req)");
    this.handle = 0n;
  }

  _take(ptr) {
    if (!ptr) throw new Error("MT SDK returned NULL pointer");
    let raw;
    try {
      raw = koffi.decode(ptr, "char", -1);
    } finally {
      this.mt_free(ptr);
    }
    const env = JSON.parse(raw);
    if (!env.ok) throw new Error(env.error || "unknown MT SDK error");
    return env.data;
  }

  version() {
    return this._take(this.mt_version());
  }

  discoverNodes(serverName, apiKey, timeoutMs = 15000) {
    return this._take(
      this.mt_discover_nodes(JSON.stringify({ server_name: serverName, api_key: apiKey, timeout_ms: timeoutMs }))
    );
  }

  create(cfg) {
    const data = this._take(this.mt_new_client(JSON.stringify(cfg)));
    this.handle = BigInt(data.handle);
    return data;
  }

  connect(timeoutMs = 30000) {
    return this._take(this.mt_connect(this.handle, timeoutMs));
  }

  clientInfo() {
    return this._take(this.mt_client_info(this.handle));
  }

  account(timeoutMs = 10000) {
    return this._take(this.mt_account(this.handle, timeoutMs));
  }

  symbols() {
    return this._take(this.mt_symbols(this.handle));
  }

  historyBars(symbol, timeframe, fromUnix, toUnix, timeoutMs = 30000) {
    return this._take(
      this.mt_history_bars(
        this.handle,
        JSON.stringify({ symbol, timeframe, from_unix: fromUnix, to_unix: toUnix, timeout_ms: timeoutMs })
      )
    );
  }

  streamQuotesStart(symbols) {
    const data = this._take(this.mt_stream_quotes_start(this.handle, JSON.stringify({ symbols })));
    return BigInt(data.sub_id);
  }

  subPoll(subId, timeoutMs = 2000) {
    return this._take(this.mt_sub_poll(subId, timeoutMs));
  }

  subStop(subId) {
    return this._take(this.mt_sub_stop(subId));
  }

  placeMarketOrder(symbol, side, volume, filling = "ioc", sl = 0, tp = 0, timeoutMs = 15000) {
    return this._take(
      this.mt_place_market_order(
        this.handle,
        JSON.stringify({ symbol, side, volume, filling, sl, tp, timeout_ms: timeoutMs })
      )
    );
  }

  closePosition(positionTicket, symbol, side, volume, filling = "ioc", timeoutMs = 15000) {
    return this._take(
      this.mt_close_position(
        this.handle,
        JSON.stringify({ position_ticket: positionTicket, symbol, side, volume, filling, timeout_ms: timeoutMs })
      )
    );
  }

  placeOrder(symbol, type, volume, price, opts = {}) {
    return this._take(
      this.mt_place_order(
        this.handle,
        JSON.stringify({ symbol, type, volume, price, filling: "return", timeout_ms: 15000, ...opts })
      )
    );
  }

  modifyOrder(orderTicket, opts = {}) {
    return this._take(
      this.mt_modify_order(this.handle, JSON.stringify({ order_ticket: orderTicket, timeout_ms: 15000, ...opts }))
    );
  }

  cancelOrder(orderTicket, symbol = "", timeoutMs = 15000) {
    return this._take(
      this.mt_cancel_order(this.handle, JSON.stringify({ order_ticket: orderTicket, symbol, timeout_ms: timeoutMs }))
    );
  }

  modifyPositionSLTP(positionTicket, sl, tp, symbol = "", timeoutMs = 15000) {
    return this._take(
      this.mt_modify_position_sltp(
        this.handle,
        JSON.stringify({ position_ticket: positionTicket, symbol, sl, tp, timeout_ms: timeoutMs })
      )
    );
  }

  close() {
    if (this.handle !== 0n) {
      const h = this.handle;
      this.handle = 0n;
      this._take(this.mt_close(h));
    }
  }
}

function main() {
  if ((!MT_SERVER && !MT_FIXED_ADDR) || !MT_LOGIN || !MT_PASSWORD || !MT_API_KEY) {
    console.error("Please fill in MT_SERVER (or MT_FIXED_ADDR), MT_LOGIN, MT_PASSWORD, and MT_API_KEY at the top of index.mjs.");
    process.exit(1);
  }

  const cli = new MtTrialClient();
  console.log("[1] Version:", cli.version());

  if (!MT_FIXED_ADDR) {
    const nodes = cli.discoverNodes(MT_SERVER, MT_API_KEY);
    console.log(`[2] Discovered ${nodes.length} nodes for ${MT_SERVER}:`, nodes.slice(0, 3));
  }

  const created = cli.create({
    fixed_address: MT_FIXED_ADDR,
    server_name: MT_SERVER,
    login: MT_LOGIN,
    password: MT_PASSWORD,
    api_key: MT_API_KEY,
    connect_timeout_ms: 30000,
    request_timeout_ms: 15000,
  });
  console.log("[3] Client created:", created);

  try {
    console.log("[4] Connected:", cli.connect(30000));
    console.log("[5] Server clock:", cli.clientInfo().server_clock);

    const acct = cli.account(10000);
    console.log(`[6] Account: Login=${acct.login} Balance=${acct.balance} ${acct.currency} Equity=${acct.equity} Synced=${acct.synced}`);

    const syms = cli.symbols();
    console.log(`[7] Cached symbols: ${syms.length}`);

    if (MT_SYMBOL) {
      const now = Math.floor(Date.now() / 1000);
      const bars = cli.historyBars(MT_SYMBOL, "H1", now - 24 * 3600, now);
      console.log(`[8] ${MT_SYMBOL} H1 bars (last 24h): ${bars.length}`);

      const subId = cli.streamQuotesStart([MT_SYMBOL]);
      try {
        let got = 0;
        for (let i = 0; i < 5 && got < 3; i++) {
          const ev = cli.subPoll(subId, 2000);
          if (ev.event === "quote") {
            console.log(`[9] Tick ${ev.payload.symbol}: bid=${ev.payload.bid} ask=${ev.payload.ask}`);
            got++;
          }
        }
      } finally {
        cli.subStop(subId);
      }

      if (ENABLE_DEMO_TRADE) {
        const opened = cli.placeMarketOrder(MT_SYMBOL, "buy", 0.01, "ioc");
        console.log("[9b] Opened market order:", opened);
        const posId = opened.position_id || opened.broker_order_id;
        if (posId) {
          const entry = Number(opened.price || 0);
          if (entry > 0) {
            console.log("[9c] Modified position SL/TP:", cli.modifyPositionSLTP(posId, +(entry * 0.99).toFixed(2), +(entry * 1.01).toFixed(2), MT_SYMBOL));
          }
          const closed = cli.closePosition(posId, MT_SYMBOL, "sell", 0.01, "ioc");
          console.log("[9d] Closed position:", closed);
          if (entry > 0) {
            const pend = cli.placeOrder(MT_SYMBOL, "buy_limit", 0.01, +(entry * 0.95).toFixed(2));
            console.log("[9e] Placed BuyLimit order:", pend);
            if (pend.broker_order_id) {
              console.log("[9f] Modified pending order:", cli.modifyOrder(pend.broker_order_id, { price: +(entry * 0.94).toFixed(2) }));
              console.log("[9g] Canceled pending order:", cli.cancelOrder(pend.broker_order_id, MT_SYMBOL));
            }
          }
        }
      }
    }
  } finally {
    cli.close();
    console.log("[10] Closed cleanly.");
  }
}

main();
