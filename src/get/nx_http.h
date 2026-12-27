#ifndef NX_HTTP_H
#define NX_HTTP_H

#include <winsock2.h>
#include <windows.h>
#include <winhttp.h>

#define NX_WIDE_(s) L"" s
#define NX_WIDE(s) NX_WIDE_(s)
#define NX_HTTP_DLL(f) __typeof__(f) *f
#define NX_HTTP_TOO_OLD ERROR_OLD_WIN_VERSION

extern struct nx_http_calls {
    NX_HTTP_DLL(WinHttpOpen);
    NX_HTTP_DLL(WinHttpConnect);
    NX_HTTP_DLL(WinHttpOpenRequest);
    NX_HTTP_DLL(WinHttpSetOption);
    NX_HTTP_DLL(WinHttpSetTimeouts);
    NX_HTTP_DLL(WinHttpSetStatusCallback);
    NX_HTTP_DLL(WinHttpSendRequest);
    NX_HTTP_DLL(WinHttpReceiveResponse);
    NX_HTTP_DLL(WinHttpQueryHeaders);
    NX_HTTP_DLL(WinHttpReadData);
    NX_HTTP_DLL(WinHttpCloseHandle);
} nx_http;

typedef struct nx_transfer {
    HINTERNET session, connection, request;
    HANDLE ready;
    LONG left;
    DWORD error, came;
    int unsafe;
    size_t size;
} nx_transfer;

int nx_http_load(void);
int nx_http_is_too_old(void);
int nx_http_begin(nx_transfer *t, const wchar_t *host, INTERNET_PORT port, int secure, const wchar_t *verb,
                  const wchar_t *path, int answer_ms);
int nx_http_is_unsafe(const nx_transfer *t, DWORD error);
int nx_http_number(const nx_transfer *t, DWORD what, DWORD *out);
void nx_http_discard(nx_transfer *t);

#endif
