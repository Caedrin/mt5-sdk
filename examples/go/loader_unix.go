//go:build linux

package main

/*
#cgo LDFLAGS: -ldl
#include <dlfcn.h>
#include <stdlib.h>

typedef void  (*mt_free_fn)(char*);
typedef char* (*mt_noarg_fn)(void);
typedef char* (*mt_str_fn)(const char*);
typedef char* (*mt_handle_fn)(long long);
typedef char* (*mt_handle_timeout_fn)(long long, int);
typedef char* (*mt_handle_str_fn)(long long, const char*);

static void  call_free(void* fn, char* p) { ((mt_free_fn)fn)(p); }
static char* call_noarg(void* fn) { return ((mt_noarg_fn)fn)(); }
static char* call_str(void* fn, const char* s) { return ((mt_str_fn)fn)(s); }
static char* call_handle(void* fn, long long h) { return ((mt_handle_fn)fn)(h); }
static char* call_handle_timeout(void* fn, long long h, int ms) { return ((mt_handle_timeout_fn)fn)(h, ms); }
static char* call_handle_str(void* fn, long long h, const char* s) { return ((mt_handle_str_fn)fn)(h, s); }
*/
import "C"
import (
	"fmt"
	"unsafe"
)

type nativeLib struct {
	handle unsafe.Pointer
	freeFn unsafe.Pointer
}

func openNativeLib(path string) (*nativeLib, error) {
	cp := C.CString(path)
	defer C.free(unsafe.Pointer(cp))
	h := C.dlopen(cp, C.RTLD_NOW)
	if h == nil {
		return nil, fmt.Errorf("dlopen(%s) failed", path)
	}
	cf := C.CString("mt_free")
	defer C.free(unsafe.Pointer(cf))
	freeFn := C.dlsym(h, cf)
	if freeFn == nil {
		C.dlclose(h)
		return nil, fmt.Errorf("missing mt_free symbol")
	}
	return &nativeLib{handle: h, freeFn: freeFn}, nil
}

func (l *nativeLib) close() {
	// Intentionally do not dlclose the Go c-shared library before process exit.
}

func (l *nativeLib) sym(name string) (unsafe.Pointer, error) {
	cn := C.CString(name)
	defer C.free(unsafe.Pointer(cn))
	p := C.dlsym(l.handle, cn)
	if p == nil {
		return nil, fmt.Errorf("missing symbol %s", name)
	}
	return p, nil
}

func (l *nativeLib) take(p *C.char) (string, error) {
	if p == nil {
		return "", fmt.Errorf("MT SDK returned NULL pointer")
	}
	raw := C.GoString(p)
	C.call_free(l.freeFn, p)
	return raw, nil
}

func (l *nativeLib) callNoArg(name string) (string, error) {
	fn, err := l.sym(name)
	if err != nil {
		return "", err
	}
	return l.take(C.call_noarg(fn))
}

func (l *nativeLib) callStr(name, arg string) (string, error) {
	fn, err := l.sym(name)
	if err != nil {
		return "", err
	}
	cs := C.CString(arg)
	defer C.free(unsafe.Pointer(cs))
	return l.take(C.call_str(fn, cs))
}

func (l *nativeLib) callHandle(name string, handle int64) (string, error) {
	fn, err := l.sym(name)
	if err != nil {
		return "", err
	}
	return l.take(C.call_handle(fn, C.longlong(handle)))
}

func (l *nativeLib) callHandleTimeout(name string, handle int64, timeoutMs int32) (string, error) {
	fn, err := l.sym(name)
	if err != nil {
		return "", err
	}
	return l.take(C.call_handle_timeout(fn, C.longlong(handle), C.int(timeoutMs)))
}

func (l *nativeLib) callHandleStr(name string, handle int64, arg string) (string, error) {
	fn, err := l.sym(name)
	if err != nil {
		return "", err
	}
	cs := C.CString(arg)
	defer C.free(unsafe.Pointer(cs))
	return l.take(C.call_handle_str(fn, C.longlong(handle), cs))
}
