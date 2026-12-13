#include <chrono>
#include <cstdint>
#include <cstdlib>
#include <filesystem>
#include <iostream>
#include <stdexcept>
#include <string>

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#else
#include <dlfcn.h>
#endif

// ======================== Configuration (Fill in before running) ========================
static const std::string MT_SERVER = "";        // Broker server name (leave empty if using MT_FIXED_ADDR)
static const std::string MT_FIXED_ADDR = "";    // Optional fixed node "host:port" (bypasses node discovery)
static const uint64_t MT_LOGIN = 0;             // Trading account login ID
static const std::string MT_PASSWORD = "";      // Trading account password
static const std::string MT_API_KEY = "";       // Authorization service API key
static const std::string MT_SYMBOL = "BTCUSD";  // Symbol name for historical bars and live quotes
// ========================================================================================

namespace fs = std::filesystem;

static std::string json_escape(const std::string& s) {
    std::string out;
    out.reserve(s.size());
    for (char c : s) {
        if (c == '\\' || c == '"') out.push_back('\\');
        out.push_back(c);
    }
    return out;
}

static int64_t extract_i64(const std::string& json, const std::string& key) {
    std::string pat = "\"" + key + "\":";
    auto pos = json.find(pat);
    if (pos == std::string::npos) throw std::runtime_error("missing field: " + key);
    pos += pat.size();
    while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\t')) ++pos;
    return std::stoll(json.substr(pos));
}

static fs::path resolve_library_path() {
#ifdef _WIN32
    const fs::path fname = "mt_windows_amd64.dll";
#else
    const fs::path fname = "libmt_linux_amd64.so";
#endif
    fs::path dir = fs::current_path();
    for (int depth = 0; depth < 6; ++depth) {
        if (fs::exists(dir / "lib" / fname)) return dir / "lib" / fname;
        if (fs::exists(dir / fname)) return dir / fname;
        if (!dir.has_parent_path() || dir == dir.parent_path()) break;
        dir = dir.parent_path();
    }
    throw std::runtime_error("Could not locate lib/" + fname.string());
}

class MtTrialClient {
public:
    using FreeFn = void (*)(char*);
    using NoArgFn = char* (*)();
    using StrArgFn = char* (*)(const char*);
    using HandleOnlyFn = char* (*)(long long);
    using HandleTimeoutFn = char* (*)(long long, int);
    using HandleStrFn = char* (*)(long long, const char*);

    explicit MtTrialClient(const fs::path& lib_path = resolve_library_path()) {
#ifdef _WIN32
        lib_ = LoadLibraryA(lib_path.string().c_str());
#else
        lib_ = dlopen(lib_path.string().c_str(), RTLD_NOW);
#endif
        if (!lib_) throw std::runtime_error("failed to load library: " + lib_path.string());

        mt_free_ = load<FreeFn>("mt_free");
        mt_version_ = load<NoArgFn>("mt_version");
        mt_discover_nodes_ = load<StrArgFn>("mt_discover_nodes");
        mt_new_client_ = load<StrArgFn>("mt_new_client");
        mt_connect_ = load<HandleTimeoutFn>("mt_connect");
        mt_close_ = load<HandleOnlyFn>("mt_close");
        mt_client_info_ = load<HandleOnlyFn>("mt_client_info");
        mt_account_ = load<HandleTimeoutFn>("mt_account");
        mt_symbols_ = load<HandleOnlyFn>("mt_symbols");
        mt_history_bars_ = load<HandleStrFn>("mt_history_bars");
        mt_stream_quotes_start_ = load<HandleStrFn>("mt_stream_quotes_start");
        mt_sub_poll_ = load<HandleTimeoutFn>("mt_sub_poll");
        mt_sub_stop_ = load<HandleOnlyFn>("mt_sub_stop");
    }

    ~MtTrialClient() {
        try { close(); } catch (...) {}
        // Intentionally do not call FreeLibrary/dlclose: Go c-shared runtimes keep
        // background GC/sysmon threads alive until process exit.
    }

    MtTrialClient(const MtTrialClient&) = delete;
    MtTrialClient& operator=(const MtTrialClient&) = delete;

    std::string version() const { return take(mt_version_()); }

    std::string discover_nodes(const std::string& server, const std::string& api_key) const {
        std::string req = "{\"server_name\":\"" + json_escape(server) +
                          "\",\"api_key\":\"" + json_escape(api_key) + "\",\"timeout_ms\":15000}";
        return take(mt_discover_nodes_(req.c_str()));
    }

    std::string create(const std::string& cfg_json) {
        std::string resp = take(mt_new_client_(cfg_json.c_str()));
        handle_ = extract_i64(resp, "handle");
        return resp;
    }

    std::string connect(int timeout_ms = 30000) const { return take(mt_connect_(handle_, timeout_ms)); }
    std::string client_info() const { return take(mt_client_info_(handle_)); }
    std::string account(int timeout_ms = 10000) const { return take(mt_account_(handle_, timeout_ms)); }
    std::string symbols() const { return take(mt_symbols_(handle_)); }

    std::string history_bars(const std::string& symbol, const std::string& tf, int64_t from_unix, int64_t to_unix) const {
        std::string req = "{\"symbol\":\"" + json_escape(symbol) +
                          "\",\"timeframe\":\"" + json_escape(tf) +
                          "\",\"from_unix\":" + std::to_string(from_unix) +
                          ",\"to_unix\":" + std::to_string(to_unix) + ",\"timeout_ms\":30000}";
        return take(mt_history_bars_(handle_, req.c_str()));
    }

    long long stream_quotes_start(const std::string& symbol) const {
        std::string req = "{\"symbols\":[\"" + json_escape(symbol) + "\"]}";
        std::string resp = take(mt_stream_quotes_start_(handle_, req.c_str()));
        return extract_i64(resp, "sub_id");
    }

    std::string sub_poll(long long sub_id, int timeout_ms = 2000) const { return take(mt_sub_poll_(sub_id, timeout_ms)); }
    std::string sub_stop(long long sub_id) const { return take(mt_sub_stop_(sub_id)); }

    void close() {
        if (handle_ != 0) {
            long long h = handle_;
            handle_ = 0;
            (void)take(mt_close_(h));
        }
    }

private:
    template <typename T>
    T load(const char* name) {
#ifdef _WIN32
        void* sym = reinterpret_cast<void*>(GetProcAddress(static_cast<HMODULE>(lib_), name));
#else
        void* sym = dlsym(lib_, name);
#endif
        if (!sym) throw std::runtime_error(std::string("missing exported symbol: ") + name);
        return reinterpret_cast<T>(sym);
    }

    std::string take(char* ptr) const {
        if (!ptr) throw std::runtime_error("MT SDK returned NULL pointer");
        std::string raw(ptr);
        mt_free_(ptr);
        if (raw.find("\"ok\":true") == std::string::npos) {
            throw std::runtime_error(raw);
        }
        return raw;
    }

    void* lib_ = nullptr;
    long long handle_ = 0;
    FreeFn mt_free_ = nullptr;
    NoArgFn mt_version_ = nullptr;
    StrArgFn mt_discover_nodes_ = nullptr;
    StrArgFn mt_new_client_ = nullptr;
    HandleTimeoutFn mt_connect_ = nullptr;
    HandleOnlyFn mt_close_ = nullptr;
    HandleOnlyFn mt_client_info_ = nullptr;
    HandleTimeoutFn mt_account_ = nullptr;
    HandleOnlyFn mt_symbols_ = nullptr;
    HandleStrFn mt_history_bars_ = nullptr;
    HandleStrFn mt_stream_quotes_start_ = nullptr;
    HandleTimeoutFn mt_sub_poll_ = nullptr;
    HandleOnlyFn mt_sub_stop_ = nullptr;
};

int main() {
    if ((MT_SERVER.empty() && MT_FIXED_ADDR.empty()) || MT_LOGIN == 0 || MT_PASSWORD.empty() || MT_API_KEY.empty()) {
        std::cerr << "Please fill in MT_SERVER (or MT_FIXED_ADDR), MT_LOGIN, MT_PASSWORD, and MT_API_KEY at the top of main.cpp.\n";
        return 1;
    }

    try {
        MtTrialClient cli;
        std::cout << "[1] Version: " << cli.version() << "\n";

        if (MT_FIXED_ADDR.empty()) {
            std::cout << "[2] Nodes: " << cli.discover_nodes(MT_SERVER, MT_API_KEY) << "\n";
        }

        std::string cfg = "{\"fixed_address\":\"" + json_escape(MT_FIXED_ADDR) +
                          "\",\"server_name\":\"" + json_escape(MT_SERVER) +
                          "\",\"login\":" + std::to_string(MT_LOGIN) +
                          ",\"password\":\"" + json_escape(MT_PASSWORD) +
                          "\",\"api_key\":\"" + json_escape(MT_API_KEY) +
                          "\",\"connect_timeout_ms\":30000,\"request_timeout_ms\":15000}";
        std::cout << "[3] Client created: " << cli.create(cfg) << "\n";
        std::cout << "[4] Connected: " << cli.connect(30000) << "\n";
        std::cout << "[5] Client info: " << cli.client_info() << "\n";
        std::cout << "[6] Account: " << cli.account(10000) << "\n";
        std::cout << "[7] Symbols response length: " << cli.symbols().size() << " bytes\n";

        if (!MT_SYMBOL.empty()) {
            auto now = std::chrono::duration_cast<std::chrono::seconds>(
                           std::chrono::system_clock::now().time_since_epoch())
                           .count();
            auto bars = cli.history_bars(MT_SYMBOL, "H1", now - 24 * 3600, now);
            std::cout << "[8] " << MT_SYMBOL << " H1 bars response length: " << bars.size() << " bytes\n";

            long long sub_id = cli.stream_quotes_start(MT_SYMBOL);
            int got = 0;
            for (int i = 0; i < 5 && got < 3; ++i) {
                auto ev = cli.sub_poll(sub_id, 2000);
                if (ev.find("\"event\":\"quote\"") != std::string::npos) {
                    std::cout << "[9] Tick: " << ev << "\n";
                    ++got;
                }
            }
            cli.sub_stop(sub_id);
        }

        cli.close();
        std::cout << "[10] Closed cleanly.\n";
    } catch (const std::exception& ex) {
        std::cerr << "Error: " << ex.what() << "\n";
        return 1;
    }
    return 0;
}
