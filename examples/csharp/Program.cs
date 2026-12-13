using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;

// ======================== Configuration (Fill in before running) ========================
const string MT_SERVER = "";        // Broker server name (leave empty if using MT_FIXED_ADDR)
const string MT_FIXED_ADDR = "";    // Optional fixed node "host:port" (bypasses node discovery)
const ulong MT_LOGIN = 0;           // Trading account login ID
const string MT_PASSWORD = "";      // Trading account password
const string MT_API_KEY = "";       // Authorization service API key
const string MT_SYMBOL = "BTCUSD";  // Symbol name for historical bars and live quotes
// ========================================================================================

if ((string.IsNullOrWhiteSpace(MT_SERVER) && string.IsNullOrWhiteSpace(MT_FIXED_ADDR))
    || MT_LOGIN == 0
    || string.IsNullOrWhiteSpace(MT_PASSWORD)
    || string.IsNullOrWhiteSpace(MT_API_KEY))
{
    Console.Error.WriteLine("Please fill in MT_SERVER (or MT_FIXED_ADDR), MT_LOGIN, MT_PASSWORD, and MT_API_KEY at the top of Program.cs.");
    return 1;
}

using var cli = new MtTrialClient();
Console.WriteLine($"[1] Version: {cli.Version().GetRawText()}");

if (string.IsNullOrWhiteSpace(MT_FIXED_ADDR))
{
    var nodes = cli.DiscoverNodes(MT_SERVER, MT_API_KEY);
    Console.WriteLine($"[2] Discovered {nodes.GetArrayLength()} nodes for {MT_SERVER}: {nodes.GetRawText()}");
}

var created = cli.Create(new
{
    fixed_address = MT_FIXED_ADDR,
    server_name = MT_SERVER,
    login = MT_LOGIN,
    password = MT_PASSWORD,
    api_key = MT_API_KEY,
    connect_timeout_ms = 30000,
    request_timeout_ms = 15000
});
Console.WriteLine($"[3] Client created: {created.GetRawText()}");

try
{
    var conn = cli.Connect(30000);
    Console.WriteLine($"[4] Connected: {conn.GetRawText()}");

    var info = cli.ClientInfo();
    Console.WriteLine($"[5] Client info: {info.GetRawText()}");

    var acct = cli.Account(10000);
    Console.WriteLine($"[6] Account: {acct.GetRawText()}");

    var syms = cli.Symbols();
    Console.WriteLine($"[7] Cached symbols: {syms.GetArrayLength()}");

    if (!string.IsNullOrWhiteSpace(MT_SYMBOL))
    {
        var now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        var bars = cli.HistoryBars(MT_SYMBOL, "H1", now - 24 * 3600, now, 30000);
        Console.WriteLine($"[8] {MT_SYMBOL} H1 bars (last 24h): {bars.GetArrayLength()}");

        var subId = cli.StreamQuotesStart(new[] { MT_SYMBOL });
        try
        {
            int got = 0;
            for (int i = 0; i < 5 && got < 3; i++)
            {
                var ev = cli.SubPoll(subId, 2000);
                if (ev.TryGetProperty("event", out var evName) && evName.GetString() == "quote")
                {
                    Console.WriteLine($"[9] Tick: {ev.GetProperty("payload").GetRawText()}");
                    got++;
                }
            }
        }
        finally
        {
            cli.SubStop(subId);
        }
    }
}
finally
{
    cli.Close();
    Console.WriteLine("[10] Closed cleanly.");
}

return 0;

sealed class MtTrialClient : IDisposable
{
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate void FreeFn(IntPtr ptr);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate IntPtr NoArgFn();
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate IntPtr StrArgFn(IntPtr json);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate IntPtr HandleOnlyFn(long handle);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate IntPtr HandleTimeoutFn(long handle, int timeoutMs);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate IntPtr HandleStrFn(long handle, IntPtr json);

    private readonly IntPtr _lib;
    private readonly FreeFn _mtFree;
    private readonly NoArgFn _mtVersion;
    private readonly StrArgFn _mtDiscoverNodes;
    private readonly StrArgFn _mtNewClient;
    private readonly HandleTimeoutFn _mtConnect;
    private readonly HandleOnlyFn _mtClose;
    private readonly HandleOnlyFn _mtClientInfo;
    private readonly HandleTimeoutFn _mtAccount;
    private readonly HandleOnlyFn _mtSymbols;
    private readonly HandleStrFn _mtHistoryBars;
    private readonly HandleStrFn _mtStreamQuotesStart;
    private readonly HandleTimeoutFn _mtSubPoll;
    private readonly HandleOnlyFn _mtSubStop;

    private long _handle;

    public MtTrialClient(string? libPath = null)
    {
        libPath ??= ResolveLibraryPath();
        _lib = NativeLibrary.Load(libPath);

        _mtFree = Load<FreeFn>("mt_free");
        _mtVersion = Load<NoArgFn>("mt_version");
        _mtDiscoverNodes = Load<StrArgFn>("mt_discover_nodes");
        _mtNewClient = Load<StrArgFn>("mt_new_client");
        _mtConnect = Load<HandleTimeoutFn>("mt_connect");
        _mtClose = Load<HandleOnlyFn>("mt_close");
        _mtClientInfo = Load<HandleOnlyFn>("mt_client_info");
        _mtAccount = Load<HandleTimeoutFn>("mt_account");
        _mtSymbols = Load<HandleOnlyFn>("mt_symbols");
        _mtHistoryBars = Load<HandleStrFn>("mt_history_bars");
        _mtStreamQuotesStart = Load<HandleStrFn>("mt_stream_quotes_start");
        _mtSubPoll = Load<HandleTimeoutFn>("mt_sub_poll");
        _mtSubStop = Load<HandleOnlyFn>("mt_sub_stop");
    }

    private T Load<T>(string name) where T : Delegate =>
        Marshal.GetDelegateForFunctionPointer<T>(NativeLibrary.GetExport(_lib, name));

    private static string ResolveLibraryPath()
    {
        bool isWin = RuntimeInformation.IsOSPlatform(OSPlatform.Windows);
        string fname = isWin ? "mt_windows_amd64.dll" : "libmt_linux_amd64.so";

        string[] bases = { AppContext.BaseDirectory, Directory.GetCurrentDirectory() };
        foreach (var b in bases)
        {
            var dir = new DirectoryInfo(b);
            for (int depth = 0; depth < 6 && dir != null; depth++, dir = dir.Parent)
            {
                string p1 = Path.Combine(dir.FullName, "lib", fname);
                if (File.Exists(p1)) return p1;
                string p2 = Path.Combine(dir.FullName, fname);
                if (File.Exists(p2)) return p2;
            }
        }
        throw new FileNotFoundException($"Could not locate lib/{fname}. Pass libPath explicitly.");
    }

    private JsonElement Take(IntPtr ptr)
    {
        if (ptr == IntPtr.Zero) throw new InvalidOperationException("MT SDK returned NULL pointer");
        string raw;
        try
        {
            raw = Marshal.PtrToStringUTF8(ptr) ?? throw new InvalidOperationException("Empty UTF-8 response");
        }
        finally
        {
            _mtFree(ptr);
        }

        using var doc = JsonDocument.Parse(raw);
        var root = doc.RootElement;
        if (!root.TryGetProperty("ok", out var ok) || !ok.GetBoolean())
        {
            string err = root.TryGetProperty("error", out var e) ? (e.GetString() ?? "unknown error") : "unknown error";
            throw new InvalidOperationException(err);
        }
        return root.TryGetProperty("data", out var data) ? data.Clone() : default;
    }

    private JsonElement CallJson(StrArgFn fn, object payload)
    {
        IntPtr p = MarshalUtf8(JsonSerializer.Serialize(payload));
        try { return Take(fn(p)); }
        finally { Marshal.FreeHGlobal(p); }
    }

    private JsonElement CallHandleJson(HandleStrFn fn, object payload)
    {
        IntPtr p = MarshalUtf8(JsonSerializer.Serialize(payload));
        try { return Take(fn(_handle, p)); }
        finally { Marshal.FreeHGlobal(p); }
    }

    private static IntPtr MarshalUtf8(string s)
    {
        byte[] bytes = Encoding.UTF8.GetBytes(s);
        IntPtr ptr = Marshal.AllocHGlobal(bytes.Length + 1);
        Marshal.Copy(bytes, 0, ptr, bytes.Length);
        Marshal.WriteByte(ptr, bytes.Length, 0);
        return ptr;
    }

    public JsonElement Version() => Take(_mtVersion());

    public JsonElement DiscoverNodes(string serverName, string apiKey, int timeoutMs = 15000) =>
        CallJson(_mtDiscoverNodes, new { server_name = serverName, api_key = apiKey, timeout_ms = timeoutMs });

    public JsonElement Create(object cfg)
    {
        var data = CallJson(_mtNewClient, cfg);
        _handle = data.GetProperty("handle").GetInt64();
        return data;
    }

    public JsonElement Connect(int timeoutMs = 30000) => Take(_mtConnect(_handle, timeoutMs));
    public JsonElement ClientInfo() => Take(_mtClientInfo(_handle));
    public JsonElement Account(int timeoutMs = 10000) => Take(_mtAccount(_handle, timeoutMs));
    public JsonElement Symbols() => Take(_mtSymbols(_handle));

    public JsonElement HistoryBars(string symbol, string timeframe, long fromUnix, long toUnix, int timeoutMs = 30000) =>
        CallHandleJson(_mtHistoryBars, new { symbol, timeframe, from_unix = fromUnix, to_unix = toUnix, timeout_ms = timeoutMs });

    public long StreamQuotesStart(string[] symbols) =>
        CallHandleJson(_mtStreamQuotesStart, new { symbols }).GetProperty("sub_id").GetInt64();

    public JsonElement SubPoll(long subId, int timeoutMs = 2000) => Take(_mtSubPoll(subId, timeoutMs));
    public JsonElement SubStop(long subId) => Take(_mtSubStop(subId));

    public void Close()
    {
        if (_handle != 0)
        {
            long h = _handle;
            _handle = 0;
            Take(_mtClose(h));
        }
    }

    public void Dispose()
    {
        try { Close(); } catch { }
        // Intentionally do not call NativeLibrary.Free: Go c-shared runtimes keep
        // background GC/sysmon threads alive until process exit.
    }
}
