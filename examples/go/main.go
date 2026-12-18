package main

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"runtime"
	"time"
)

// ======================== Configuration (Fill in before running) ========================
const (
	MT_SERVER     = ""       // Broker server name (leave empty if using MT_FIXED_ADDR)
	MT_FIXED_ADDR = ""       // Optional fixed node "host:port" (bypasses node discovery)
	MT_LOGIN      = uint64(0) // Trading account login ID
	MT_PASSWORD   = ""       // Trading account password
	MT_API_KEY        = ""       // Authorization service API key
	MT_SYMBOL         = "BTCUSD" // Symbol name for historical bars, live quotes, and optional demo trade
	ENABLE_DEMO_TRADE = false    // Set true ONLY on a demo account to test market open + close (0.01 lot)
)

// ========================================================================================

type envelope struct {
	OK    bool            `json:"ok"`
	Data  json.RawMessage `json:"data"`
	Error string          `json:"error"`
}

func unwrap(raw string, err error) (json.RawMessage, error) {
	if err != nil {
		return nil, err
	}
	var env envelope
	if err := json.Unmarshal([]byte(raw), &env); err != nil {
		return nil, err
	}
	if !env.OK {
		if env.Error == "" {
			return nil, errors.New("unknown MT SDK error")
		}
		return nil, errors.New(env.Error)
	}
	return env.Data, nil
}

func resolveLibraryPath() (string, error) {
	fname := "libmt_linux_amd64.so"
	if runtime.GOOS == "windows" {
		fname = "mt_windows_amd64.dll"
	}
	cwd, err := os.Getwd()
	if err != nil {
		return "", err
	}
	dir := cwd
	for depth := 0; depth < 6; depth++ {
		if p := filepath.Join(dir, "lib", fname); fileExists(p) {
			return p, nil
		}
		if p := filepath.Join(dir, fname); fileExists(p) {
			return p, nil
		}
		parent := filepath.Dir(dir)
		if parent == dir {
			break
		}
		dir = parent
	}
	return "", fmt.Errorf("could not locate lib/%s", fname)
}

func fileExists(p string) bool {
	st, err := os.Stat(p)
	return err == nil && !st.IsDir()
}

func mustJSON(v any) string {
	b, err := json.Marshal(v)
	if err != nil {
		panic(err)
	}
	return string(b)
}

func main() {
	if (MT_SERVER == "" && MT_FIXED_ADDR == "") || MT_LOGIN == 0 || MT_PASSWORD == "" || MT_API_KEY == "" {
		fmt.Fprintln(os.Stderr, "Please fill in MT_SERVER (or MT_FIXED_ADDR), MT_LOGIN, MT_PASSWORD, and MT_API_KEY at the top of main.go.")
		os.Exit(1)
	}

	libPath, err := resolveLibraryPath()
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	lib, err := openNativeLib(libPath)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	defer lib.close()

	ver, err := unwrap(lib.callNoArg("mt_version"))
	if err != nil {
		fmt.Fprintln(os.Stderr, "mt_version:", err)
		os.Exit(1)
	}
	fmt.Println("[1] Version:", string(ver))

	if MT_FIXED_ADDR == "" {
		nodes, err := unwrap(lib.callStr("mt_discover_nodes", mustJSON(map[string]any{
			"server_name": MT_SERVER,
			"api_key":     MT_API_KEY,
			"timeout_ms":  15000,
		})))
		if err != nil {
			fmt.Fprintln(os.Stderr, "mt_discover_nodes:", err)
			os.Exit(1)
		}
		fmt.Println("[2] Nodes:", string(nodes))
	}

	createdRaw, err := unwrap(lib.callStr("mt_new_client", mustJSON(map[string]any{
		"fixed_address":      MT_FIXED_ADDR,
		"server_name":        MT_SERVER,
		"login":              MT_LOGIN,
		"password":           MT_PASSWORD,
		"api_key":            MT_API_KEY,
		"connect_timeout_ms": 30000,
		"request_timeout_ms": 15000,
	})))
	if err != nil {
		fmt.Fprintln(os.Stderr, "mt_new_client:", err)
		os.Exit(1)
	}
	var created struct {
		Handle int64 `json:"handle"`
	}
	_ = json.Unmarshal(createdRaw, &created)
	fmt.Println("[3] Client created:", string(createdRaw))

	defer func() {
		_, _ = unwrap(lib.callHandle("mt_close", created.Handle))
		fmt.Println("[10] Closed cleanly.")
	}()

	conn, err := unwrap(lib.callHandleTimeout("mt_connect", created.Handle, 30000))
	if err != nil {
		fmt.Fprintln(os.Stderr, "mt_connect:", err)
		os.Exit(1)
	}
	fmt.Println("[4] Connected:", string(conn))

	info, err := unwrap(lib.callHandle("mt_client_info", created.Handle))
	if err == nil {
		fmt.Println("[5] Client info:", string(info))
	}

	acct, err := unwrap(lib.callHandleTimeout("mt_account", created.Handle, 10000))
	if err != nil {
		fmt.Fprintln(os.Stderr, "mt_account:", err)
		os.Exit(1)
	}
	fmt.Println("[6] Account:", string(acct))

	symsRaw, err := unwrap(lib.callHandle("mt_symbols", created.Handle))
	if err == nil {
		var syms []json.RawMessage
		_ = json.Unmarshal(symsRaw, &syms)
		fmt.Printf("[7] Cached symbols: %d\n", len(syms))
	}

	if MT_SYMBOL != "" {
		now := time.Now().Unix()
		barsRaw, err := unwrap(lib.callHandleStr("mt_history_bars", created.Handle, mustJSON(map[string]any{
			"symbol":     MT_SYMBOL,
			"timeframe":  "H1",
			"from_unix":  now - 24*3600,
			"to_unix":    now,
			"timeout_ms": 30000,
		})))
		if err == nil {
			var bars []json.RawMessage
			_ = json.Unmarshal(barsRaw, &bars)
			fmt.Printf("[8] %s H1 bars (last 24h): %d\n", MT_SYMBOL, len(bars))
		}

		subRaw, err := unwrap(lib.callHandleStr("mt_stream_quotes_start", created.Handle, mustJSON(map[string]any{
			"symbols": []string{MT_SYMBOL},
		})))
		if err == nil {
			var sub struct {
				SubID int64 `json:"sub_id"`
			}
			_ = json.Unmarshal(subRaw, &sub)
			got := 0
			for i := 0; i < 5 && got < 3; i++ {
				evRaw, err := unwrap(lib.callHandleTimeout("mt_sub_poll", sub.SubID, 2000))
				if err != nil {
					break
				}
				var ev struct {
					Event   string          `json:"event"`
					Payload json.RawMessage `json:"payload"`
				}
				_ = json.Unmarshal(evRaw, &ev)
				if ev.Event == "quote" {
					fmt.Println("[9] Tick:", string(ev.Payload))
					got++
				}
			}
			_, _ = unwrap(lib.callHandle("mt_sub_stop", sub.SubID))
		}

		if ENABLE_DEMO_TRADE {
			openedRaw, err := unwrap(lib.callHandleStr("mt_place_market_order", created.Handle, mustJSON(map[string]any{
				"symbol":     MT_SYMBOL,
				"side":       "buy",
				"volume":     0.01,
				"filling":    "ioc",
				"timeout_ms": 15000,
			})))
			if err != nil {
				fmt.Fprintln(os.Stderr, "mt_place_market_order:", err)
			} else {
				fmt.Println("[9b] Opened market order:", string(openedRaw))
				var ord struct {
					PositionID    uint64  `json:"position_id"`
					BrokerOrderID uint64  `json:"broker_order_id"`
					Price         float64 `json:"price"`
				}
				_ = json.Unmarshal(openedRaw, &ord)
				posID := ord.PositionID
				if posID == 0 {
					posID = ord.BrokerOrderID
				}
				if posID > 0 {
					if ord.Price > 0 {
						if modRaw, err := unwrap(lib.callHandleStr("mt_modify_position_sltp", created.Handle, mustJSON(map[string]any{
							"position_ticket": posID,
							"symbol":          MT_SYMBOL,
							"sl":              float64(int(ord.Price*0.99*100)) / 100,
							"tp":              float64(int(ord.Price*1.01*100)) / 100,
							"timeout_ms":      15000,
						}))); err == nil {
							fmt.Println("[9c] Modified position SL/TP:", string(modRaw))
						}
					}
					closedRaw, err := unwrap(lib.callHandleStr("mt_close_position", created.Handle, mustJSON(map[string]any{
						"position_ticket": posID,
						"symbol":          MT_SYMBOL,
						"side":            "sell",
						"volume":          0.01,
						"filling":         "ioc",
						"timeout_ms":      15000,
					})))
					if err != nil {
						fmt.Fprintln(os.Stderr, "mt_close_position:", err)
					} else {
						fmt.Println("[9d] Closed position:", string(closedRaw))
					}
					if ord.Price > 0 {
						if pendRaw, err := unwrap(lib.callHandleStr("mt_place_order", created.Handle, mustJSON(map[string]any{
							"symbol":     MT_SYMBOL,
							"type":       "buy_limit",
							"volume":     0.01,
							"price":      float64(int(ord.Price*0.95*100)) / 100,
							"filling":    "return",
							"timeout_ms": 15000,
						}))); err == nil {
							fmt.Println("[9e] Placed BuyLimit order:", string(pendRaw))
							var pend struct {
								BrokerOrderID uint64 `json:"broker_order_id"`
							}
							_ = json.Unmarshal(pendRaw, &pend)
							if pend.BrokerOrderID > 0 {
								if modOrd, err := unwrap(lib.callHandleStr("mt_modify_order", created.Handle, mustJSON(map[string]any{
									"order_ticket": pend.BrokerOrderID,
									"price":        float64(int(ord.Price*0.94*100)) / 100,
									"timeout_ms":   15000,
								}))); err == nil {
									fmt.Println("[9f] Modified pending order:", string(modOrd))
								}
								if cancelRaw, err := unwrap(lib.callHandleStr("mt_cancel_order", created.Handle, mustJSON(map[string]any{
									"order_ticket": pend.BrokerOrderID,
									"symbol":       MT_SYMBOL,
									"timeout_ms":   15000,
								}))); err == nil {
									fmt.Println("[9g] Canceled pending order:", string(cancelRaw))
								}
							}
						}
					}
				}
			}
		}
	}
}
