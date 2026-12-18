use std::ffi::{c_char, c_int, c_longlong, CStr, CString};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

// ======================== Configuration (Fill in before running) ========================
const MT_SERVER: &str = "";        // Broker server name (leave empty if using MT_FIXED_ADDR)
const MT_FIXED_ADDR: &str = "";    // Optional fixed node "host:port" (bypasses node discovery)
const MT_LOGIN: u64 = 0;           // Trading account login ID
const MT_PASSWORD: &str = "";      // Trading account password
const MT_API_KEY: &str = "";       // Authorization service API key
const MT_SYMBOL: &str = "BTCUSD";  // Symbol name for historical bars, live quotes, and optional demo trade
const ENABLE_DEMO_TRADE: bool = false; // Set true ONLY on a demo account to test market open + close (0.01 lot)
// ========================================================================================

type FreeFn = unsafe extern "C" fn(*mut c_char);
type NoArgFn = unsafe extern "C" fn() -> *mut c_char;
type StrArgFn = unsafe extern "C" fn(*const c_char) -> *mut c_char;
type HandleOnlyFn = unsafe extern "C" fn(c_longlong) -> *mut c_char;
type HandleTimeoutFn = unsafe extern "C" fn(c_longlong, c_int) -> *mut c_char;
type HandleStrFn = unsafe extern "C" fn(c_longlong, *const c_char) -> *mut c_char;

#[cfg(windows)]
mod dynlib {
    use std::ffi::{c_char, c_void, CString};
    use std::path::Path;

    extern "system" {
        fn LoadLibraryA(lpLibFileName: *const c_char) -> *mut c_void;
        fn GetProcAddress(hModule: *mut c_void, lpProcName: *const c_char) -> *mut c_void;
    }

    pub struct Library(*mut c_void);

    impl Library {
        pub fn open(path: &Path) -> Result<Self, String> {
            let cpath = CString::new(path.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
            let h = unsafe { LoadLibraryA(cpath.as_ptr()) };
            if h.is_null() {
                return Err(format!("LoadLibraryA failed for {}", path.display()));
            }
            Ok(Self(h))
        }

        pub unsafe fn symbol<T>(&self, name: &str) -> Result<T, String> {
            let cname = CString::new(name).map_err(|e| e.to_string())?;
            let p = GetProcAddress(self.0, cname.as_ptr());
            if p.is_null() {
                return Err(format!("missing exported symbol {name}"));
            }
            Ok(std::mem::transmute_copy(&p))
        }
    }

    // Intentionally do not call FreeLibrary on Drop: Go c-shared runtimes keep
    // background GC/sysmon threads alive until process exit.
}

#[cfg(unix)]
mod dynlib {
    use std::ffi::{c_char, c_int, c_void, CString};
    use std::path::Path;

    const RTLD_NOW: c_int = 2;

    extern "C" {
        fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }

    pub struct Library(*mut c_void);

    impl Library {
        pub fn open(path: &Path) -> Result<Self, String> {
            let cpath = CString::new(path.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
            let h = unsafe { dlopen(cpath.as_ptr(), RTLD_NOW) };
            if h.is_null() {
                return Err(format!("dlopen failed for {}", path.display()));
            }
            Ok(Self(h))
        }

        pub unsafe fn symbol<T>(&self, name: &str) -> Result<T, String> {
            let cname = CString::new(name).map_err(|e| e.to_string())?;
            let p = dlsym(self.0, cname.as_ptr());
            if p.is_null() {
                return Err(format!("missing exported symbol {name}"));
            }
            Ok(std::mem::transmute_copy(&p))
        }
    }

    // Intentionally do not call dlclose on Drop: Go c-shared runtimes keep
    // background GC/sysmon threads alive until process exit.
}

struct MtTrialClient {
    _lib: dynlib::Library,
    mt_free: FreeFn,
    mt_version: NoArgFn,
    mt_discover_nodes: StrArgFn,
    mt_new_client: StrArgFn,
    mt_connect: HandleTimeoutFn,
    mt_close: HandleOnlyFn,
    mt_client_info: HandleOnlyFn,
    mt_account: HandleTimeoutFn,
    mt_symbols: HandleOnlyFn,
    mt_history_bars: HandleStrFn,
    mt_stream_quotes_start: HandleStrFn,
    mt_sub_poll: HandleTimeoutFn,
    mt_sub_stop: HandleOnlyFn,
    mt_place_market_order: HandleStrFn,
    mt_close_position: HandleStrFn,
    mt_place_order: HandleStrFn,
    mt_modify_order: HandleStrFn,
    mt_cancel_order: HandleStrFn,
    mt_modify_position_sltp: HandleStrFn,
    handle: i64,
}

impl MtTrialClient {
    fn open(path: Option<&Path>) -> Result<Self, String> {
        let resolved = match path {
            Some(p) => p.to_path_buf(),
            None => resolve_library_path()?,
        };
        let lib = dynlib::Library::open(&resolved)?;
        unsafe {
            Ok(Self {
                mt_free: lib.symbol("mt_free")?,
                mt_version: lib.symbol("mt_version")?,
                mt_discover_nodes: lib.symbol("mt_discover_nodes")?,
                mt_new_client: lib.symbol("mt_new_client")?,
                mt_connect: lib.symbol("mt_connect")?,
                mt_close: lib.symbol("mt_close")?,
                mt_client_info: lib.symbol("mt_client_info")?,
                mt_account: lib.symbol("mt_account")?,
                mt_symbols: lib.symbol("mt_symbols")?,
                mt_history_bars: lib.symbol("mt_history_bars")?,
                mt_stream_quotes_start: lib.symbol("mt_stream_quotes_start")?,
                mt_sub_poll: lib.symbol("mt_sub_poll")?,
                mt_sub_stop: lib.symbol("mt_sub_stop")?,
                mt_place_market_order: lib.symbol("mt_place_market_order")?,
                mt_close_position: lib.symbol("mt_close_position")?,
                mt_place_order: lib.symbol("mt_place_order")?,
                mt_modify_order: lib.symbol("mt_modify_order")?,
                mt_cancel_order: lib.symbol("mt_cancel_order")?,
                mt_modify_position_sltp: lib.symbol("mt_modify_position_sltp")?,
                _lib: lib,
                handle: 0,
            })
        }
    }

    fn take(&self, ptr: *mut c_char) -> Result<String, String> {
        if ptr.is_null() {
            return Err("MT SDK returned NULL pointer".into());
        }
        let raw = unsafe {
            let s = CStr::from_ptr(ptr).to_string_lossy().into_owned();
            (self.mt_free)(ptr);
            s
        };
        if !raw.contains("\"ok\":true") {
            return Err(raw);
        }
        Ok(raw)
    }

    fn version(&self) -> Result<String, String> {
        self.take(unsafe { (self.mt_version)() })
    }

    fn discover_nodes(&self, server: &str, api_key: &str) -> Result<String, String> {
        let req = CString::new(format!(
            r#"{{"server_name":"{}","api_key":"{}","timeout_ms":15000}}"#,
            json_escape(server),
            json_escape(api_key)
        ))
        .map_err(|e| e.to_string())?;
        self.take(unsafe { (self.mt_discover_nodes)(req.as_ptr()) })
    }

    fn create(&mut self, cfg_json: &str) -> Result<String, String> {
        let req = CString::new(cfg_json).map_err(|e| e.to_string())?;
        let resp = self.take(unsafe { (self.mt_new_client)(req.as_ptr()) })?;
        self.handle = extract_i64_field(&resp, "handle")
            .ok_or_else(|| format!("missing handle in response: {resp}"))?;
        Ok(resp)
    }

    fn connect(&self, timeout_ms: i32) -> Result<String, String> {
        self.take(unsafe { (self.mt_connect)(self.handle, timeout_ms) })
    }

    fn client_info(&self) -> Result<String, String> {
        self.take(unsafe { (self.mt_client_info)(self.handle) })
    }

    fn account(&self, timeout_ms: i32) -> Result<String, String> {
        self.take(unsafe { (self.mt_account)(self.handle, timeout_ms) })
    }

    fn symbols(&self) -> Result<String, String> {
        self.take(unsafe { (self.mt_symbols)(self.handle) })
    }

    fn history_bars(&self, symbol: &str, timeframe: &str, from_unix: i64, to_unix: i64) -> Result<String, String> {
        let req = CString::new(format!(
            r#"{{"symbol":"{}","timeframe":"{}","from_unix":{},"to_unix":{},"timeout_ms":30000}}"#,
            json_escape(symbol),
            json_escape(timeframe),
            from_unix,
            to_unix
        ))
        .map_err(|e| e.to_string())?;
        self.take(unsafe { (self.mt_history_bars)(self.handle, req.as_ptr()) })
    }

    fn stream_quotes_start(&self, symbol: &str) -> Result<i64, String> {
        let req = CString::new(format!(r#"{{"symbols":["{}"]}}"#, json_escape(symbol)))
            .map_err(|e| e.to_string())?;
        let resp = self.take(unsafe { (self.mt_stream_quotes_start)(self.handle, req.as_ptr()) })?;
        extract_i64_field(&resp, "sub_id")
            .ok_or_else(|| format!("missing sub_id in response: {resp}"))
    }

    fn sub_poll(&self, sub_id: i64, timeout_ms: i32) -> Result<String, String> {
        self.take(unsafe { (self.mt_sub_poll)(sub_id, timeout_ms) })
    }

    fn sub_stop(&self, sub_id: i64) -> Result<String, String> {
        self.take(unsafe { (self.mt_sub_stop)(sub_id) })
    }

    fn place_market_order(&self, symbol: &str, side: &str, volume: f64, filling: &str) -> Result<String, String> {
        let req = CString::new(format!(
            r#"{{"symbol":"{}","side":"{}","volume":{},"filling":"{}","timeout_ms":15000}}"#,
            json_escape(symbol),
            json_escape(side),
            volume,
            json_escape(filling)
        ))
        .map_err(|e| e.to_string())?;
        self.take(unsafe { (self.mt_place_market_order)(self.handle, req.as_ptr()) })
    }

    fn close_position(&self, ticket: i64, symbol: &str, side: &str, volume: f64, filling: &str) -> Result<String, String> {
        let req = CString::new(format!(
            r#"{{"position_ticket":{},"symbol":"{}","side":"{}","volume":{},"filling":"{}","timeout_ms":15000}}"#,
            ticket,
            json_escape(symbol),
            json_escape(side),
            volume,
            json_escape(filling)
        ))
        .map_err(|e| e.to_string())?;
        self.take(unsafe { (self.mt_close_position)(self.handle, req.as_ptr()) })
    }

    #[allow(dead_code)]
    fn place_order(&self, symbol: &str, order_type: &str, volume: f64, price: f64, filling: &str) -> Result<String, String> {
        let req = CString::new(format!(
            r#"{{"symbol":"{}","type":"{}","volume":{},"price":{},"filling":"{}","timeout_ms":15000}}"#,
            json_escape(symbol),
            json_escape(order_type),
            volume,
            price,
            json_escape(filling)
        ))
        .map_err(|e| e.to_string())?;
        self.take(unsafe { (self.mt_place_order)(self.handle, req.as_ptr()) })
    }

    #[allow(dead_code)]
    fn modify_order(&self, ticket: i64, price: f64, sl: f64, tp: f64) -> Result<String, String> {
        let req = CString::new(format!(
            r#"{{"order_ticket":{},"price":{},"sl":{},"tp":{},"timeout_ms":15000}}"#,
            ticket, price, sl, tp
        ))
        .map_err(|e| e.to_string())?;
        self.take(unsafe { (self.mt_modify_order)(self.handle, req.as_ptr()) })
    }

    #[allow(dead_code)]
    fn cancel_order(&self, ticket: i64, symbol: &str) -> Result<String, String> {
        let req = CString::new(format!(
            r#"{{"order_ticket":{},"symbol":"{}","timeout_ms":15000}}"#,
            ticket,
            json_escape(symbol)
        ))
        .map_err(|e| e.to_string())?;
        self.take(unsafe { (self.mt_cancel_order)(self.handle, req.as_ptr()) })
    }

    #[allow(dead_code)]
    fn modify_position_sltp(&self, ticket: i64, sl: f64, tp: f64, symbol: &str) -> Result<String, String> {
        let req = CString::new(format!(
            r#"{{"position_ticket":{},"symbol":"{}","sl":{},"tp":{},"timeout_ms":15000}}"#,
            ticket,
            json_escape(symbol),
            sl,
            tp
        ))
        .map_err(|e| e.to_string())?;
        self.take(unsafe { (self.mt_modify_position_sltp)(self.handle, req.as_ptr()) })
    }

    fn close(&mut self) {
        if self.handle != 0 {
            let h = self.handle;
            self.handle = 0;
            let _ = self.take(unsafe { (self.mt_close)(h) });
        }
    }
}

impl Drop for MtTrialClient {
    fn drop(&mut self) {
        self.close();
    }
}

fn resolve_library_path() -> Result<PathBuf, String> {
    let fname = if cfg!(windows) {
        "mt_windows_amd64.dll"
    } else {
        "libmt_linux_amd64.so"
    };
    let mut roots = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(p) = exe.parent() {
            roots.push(p.to_path_buf());
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }
    for root in roots {
        let mut dir = Some(root.as_path());
        for _ in 0..6 {
            if let Some(d) = dir {
                let p1 = d.join("lib").join(fname);
                if p1.exists() {
                    return Ok(p1);
                }
                let p2 = d.join(fname);
                if p2.exists() {
                    return Ok(p2);
                }
                dir = d.parent();
            }
        }
    }
    Err(format!("Could not locate lib/{fname}"))
}

fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn extract_i64_field(json: &str, key: &str) -> Option<i64> {
    let pat = format!("\"{key}\":");
    let start = json.find(&pat)? + pat.len();
    let rest = json[start..].trim_start();
    let end = rest
        .find(|c: char| !c.is_ascii_digit() && c != '-')
        .unwrap_or(rest.len());
    rest[..end].parse::<i64>().ok()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if (MT_SERVER.is_empty() && MT_FIXED_ADDR.is_empty())
        || MT_LOGIN == 0
        || MT_PASSWORD.is_empty()
        || MT_API_KEY.is_empty()
    {
        eprintln!("Please fill in MT_SERVER (or MT_FIXED_ADDR), MT_LOGIN, MT_PASSWORD, and MT_API_KEY at the top of src/main.rs.");
        std::process::exit(1);
    }

    let mut cli = MtTrialClient::open(None)?;
    println!("[1] Version: {}", cli.version()?);

    if MT_FIXED_ADDR.is_empty() {
        println!("[2] Nodes: {}", cli.discover_nodes(MT_SERVER, MT_API_KEY)?);
    }

    let cfg = format!(
        r#"{{"fixed_address":"{}","server_name":"{}","login":{},"password":"{}","api_key":"{}","connect_timeout_ms":30000,"request_timeout_ms":15000}}"#,
        json_escape(MT_FIXED_ADDR),
        json_escape(MT_SERVER),
        MT_LOGIN,
        json_escape(MT_PASSWORD),
        json_escape(MT_API_KEY)
    );
    println!("[3] Client created: {}", cli.create(&cfg)?);
    println!("[4] Connected: {}", cli.connect(30000)?);
    println!("[5] Client info: {}", cli.client_info()?);
    println!("[6] Account: {}", cli.account(10000)?);
    println!("[7] Symbols response length: {} bytes", cli.symbols()?.len());

    if !MT_SYMBOL.is_empty() {
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;
        let bars = cli.history_bars(MT_SYMBOL, "H1", now - 24 * 3600, now)?;
        println!("[8] {} H1 bars response length: {} bytes", MT_SYMBOL, bars.len());

        let sub_id = cli.stream_quotes_start(MT_SYMBOL)?;
        let mut got = 0;
        for _ in 0..5 {
            let ev = cli.sub_poll(sub_id, 2000)?;
            if ev.contains("\"event\":\"quote\"") {
                println!("[9] Tick: {}", ev);
                got += 1;
                if got >= 3 {
                    break;
                }
            }
        }
        let _ = cli.sub_stop(sub_id);

        if ENABLE_DEMO_TRADE {
            let opened = cli.place_market_order(MT_SYMBOL, "buy", 0.01, "ioc")?;
            println!("[9b] Opened market order: {}", opened);
            let pos_id = extract_i64_field(&opened, "position_id")
                .filter(|&v| v > 0)
                .or_else(|| extract_i64_field(&opened, "broker_order_id"))
                .unwrap_or(0);
            if pos_id > 0 {
                let closed = cli.close_position(pos_id, MT_SYMBOL, "sell", 0.01, "ioc")?;
                println!("[9c] Closed position: {}", closed);
            }
        }
    }

    cli.close();
    println!("[10] Closed cleanly.");
    Ok(())
}
