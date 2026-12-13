//go:build windows

package main

import (
	"fmt"
	"syscall"
	"unsafe"
)

type nativeLib struct {
	dll *syscall.DLL
}

func openNativeLib(path string) (*nativeLib, error) {
	dll, err := syscall.LoadDLL(path)
	if err != nil {
		return nil, fmt.Errorf("LoadDLL(%s): %w", path, err)
	}
	return &nativeLib{dll: dll}, nil
}

func (l *nativeLib) close() {
	// Intentionally do not unload the Go c-shared DLL before process exit.
}

func cStringPtr(s string) ([]byte, uintptr) {
	b := append([]byte(s), 0)
	return b, uintptr(unsafe.Pointer(&b[0]))
}

func goStringFromPtr(p uintptr) string {
	if p == 0 {
		return ""
	}
	var out []byte
	for i := uintptr(0); ; i++ {
		b := *(*byte)(unsafe.Pointer(p + i))
		if b == 0 {
			break
		}
		out = append(out, b)
	}
	return string(out)
}

func (l *nativeLib) take(p uintptr) (string, error) {
	if p == 0 {
		return "", fmt.Errorf("MT SDK returned NULL pointer")
	}
	raw := goStringFromPtr(p)
	proc, err := l.dll.FindProc("mt_free")
	if err == nil {
		_, _, _ = proc.Call(p)
	}
	return raw, nil
}

func (l *nativeLib) callNoArg(name string) (string, error) {
	proc, err := l.dll.FindProc(name)
	if err != nil {
		return "", err
	}
	r, _, _ := proc.Call()
	return l.take(r)
}

func (l *nativeLib) callStr(name, arg string) (string, error) {
	proc, err := l.dll.FindProc(name)
	if err != nil {
		return "", err
	}
	buf, ptr := cStringPtr(arg)
	r, _, _ := proc.Call(ptr)
	_ = buf
	return l.take(r)
}

func (l *nativeLib) callHandle(name string, handle int64) (string, error) {
	proc, err := l.dll.FindProc(name)
	if err != nil {
		return "", err
	}
	r, _, _ := proc.Call(uintptr(handle))
	return l.take(r)
}

func (l *nativeLib) callHandleTimeout(name string, handle int64, timeoutMs int32) (string, error) {
	proc, err := l.dll.FindProc(name)
	if err != nil {
		return "", err
	}
	r, _, _ := proc.Call(uintptr(handle), uintptr(timeoutMs))
	return l.take(r)
}

func (l *nativeLib) callHandleStr(name string, handle int64, arg string) (string, error) {
	proc, err := l.dll.FindProc(name)
	if err != nil {
		return "", err
	}
	buf, ptr := cStringPtr(arg)
	r, _, _ := proc.Call(uintptr(handle), ptr)
	_ = buf
	return l.take(r)
}
