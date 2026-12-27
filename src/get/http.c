#include "nx_http.h"
#include "nx_get.h"

#include <stdlib.h>
#include <wchar.h>

enum { CONNECT_MS = 10000 };

struct nx_http_calls nx_http;

static HMODULE beside_kernel32(const wchar_t *name)
{
    wchar_t path[MAX_PATH + 16], *at;
    DWORD n = GetModuleFileNameW(GetModuleHandleW(L"kernel32.dll"), path, MAX_PATH);
    if (!n || n >= MAX_PATH || !(at = wcsrchr(path, L'\\')))
        return NULL;
    wcscpy(at + 1, name);
    return LoadLibraryExW(path, NULL, LOAD_WITH_ALTERED_SEARCH_PATH);
}

unsigned nx_windows(void)
{
    typedef LONG(WINAPI * ask)(OSVERSIONINFOW *);
    OSVERSIONINFOW v = {.dwOSVersionInfoSize = sizeof v};
    ask version = (ask)(void (*)(void))GetProcAddress(GetModuleHandleW(L"ntdll.dll"), "RtlGetVersion");
    return version && !version(&v) ? v.dwMajorVersion << 8 | v.dwMinorVersion : ~0u;
}

int nx_http_load(void)
{
    static LONG state;
    HMODULE m;
    if (state)
        return state;
    m = beside_kernel32(L"winhttp.dll");
    if (!m)
        return 0;
#define NEED(f)                                                                                    \
    if (!(nx_http.f = (__typeof__(nx_http.f))(void (*)(void))GetProcAddress(m, #f)))                       \
    return 0
    NEED(WinHttpOpen);
    NEED(WinHttpConnect);
    NEED(WinHttpOpenRequest);
    NEED(WinHttpSetOption);
    NEED(WinHttpSetTimeouts);
    NEED(WinHttpSetStatusCallback);
    NEED(WinHttpSendRequest);
    NEED(WinHttpReceiveResponse);
    NEED(WinHttpQueryHeaders);
    NEED(WinHttpReadData);
    NEED(WinHttpCloseHandle);
    return state = 1;
}

static void drop(nx_transfer *t)
{
    if (t->request && !InterlockedExchange(&t->left, 1))
        return;
    if (t->ready)
        CloseHandle(t->ready);
    SecureZeroMemory(t, t->size);
    free(t);
}

static void CALLBACK on_status(HINTERNET handle, DWORD_PTR context, DWORD status, void *info, DWORD len)
{
    nx_transfer *t = (nx_transfer *)context;
    (void)handle;
    if (!t)
        return;
    switch (status) {
    case WINHTTP_CALLBACK_STATUS_SECURE_FAILURE:
        t->unsafe = 1;
        return;
    case WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING:
        drop(t);
        return;
    case WINHTTP_CALLBACK_STATUS_REQUEST_ERROR:
        t->error = ((WINHTTP_ASYNC_RESULT *)info)->dwError;
        if (nx_http_is_unsafe(t, t->error) && nx_windows() < NX_WINDOWS_7)
            t->error = NX_HTTP_TOO_OLD;
        break;
    case WINHTTP_CALLBACK_STATUS_READ_COMPLETE:
        t->came = len;
        break;
    case WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE:
    case WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE:
        break;
    default:
        return;
    }
    SetEvent(t->ready);
}

static int set(HINTERNET handle, DWORD option, DWORD value)
{
    return nx_http.WinHttpSetOption(handle, option, &value, sizeof value);
}

static int set_protocols(HINTERNET session)
{
    return set(session, WINHTTP_OPTION_SECURE_PROTOCOLS,
               WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3) ||
           set(session, WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2);
}

int nx_http_is_too_old(void)
{
    HINTERNET session = nx_http_load() ? nx_http.WinHttpOpen(L"Nextural", WINHTTP_ACCESS_TYPE_NO_PROXY, NULL, NULL, 0) : NULL;
    int old = session && !set_protocols(session);
    if (session)
        nx_http.WinHttpCloseHandle(session);
    return old;
}

int nx_http_begin(nx_transfer *t, const wchar_t *host, INTERNET_PORT port, int secure, const wchar_t *verb,
                  const wchar_t *path, int answer_ms)
{
    DWORD_PTR context = (DWORD_PTR)t;
    t->ready = CreateEventW(NULL, FALSE, FALSE, NULL);
    if (!t->ready)
        return 0;
    t->session = nx_http.WinHttpOpen(L"Nextural", WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, NULL, NULL, WINHTTP_FLAG_ASYNC);
    if (!t->session)
        t->session = nx_http.WinHttpOpen(L"Nextural", WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, NULL, NULL, WINHTTP_FLAG_ASYNC);
    if (!t->session)
        return 0;
    if (!set_protocols(t->session)) {
        t->error = NX_HTTP_TOO_OLD;
        return 0;
    }
    if (!nx_http.WinHttpSetTimeouts(t->session, CONNECT_MS, CONNECT_MS, CONNECT_MS, answer_ms) ||
        !set(t->session, WINHTTP_OPTION_RECEIVE_RESPONSE_TIMEOUT, (DWORD)answer_ms))
        return 0;
    t->connection = nx_http.WinHttpConnect(t->session, host, port, 0);
    if (!t->connection)
        return 0;
    t->request = nx_http.WinHttpOpenRequest(t->connection, verb, path, NULL, WINHTTP_NO_REFERER,
                                            WINHTTP_DEFAULT_ACCEPT_TYPES, secure ? WINHTTP_FLAG_SECURE : 0);
    return t->request && nx_http.WinHttpSetOption(t->request, WINHTTP_OPTION_CONTEXT_VALUE, &context, sizeof context) &&
           nx_http.WinHttpSetStatusCallback(t->request, on_status, WINHTTP_CALLBACK_FLAG_ALL_NOTIFICATIONS, 0) !=
               WINHTTP_INVALID_STATUS_CALLBACK &&
           set(t->request, WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER) &&
           set(t->request, WINHTTP_OPTION_DISABLE_FEATURE,
               WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_AUTHENTICATION);
}

int nx_http_is_unsafe(const nx_transfer *t, DWORD error)
{
    return t->unsafe || error == ERROR_WINHTTP_SECURE_FAILURE || error == ERROR_WINHTTP_SECURE_CHANNEL_ERROR ||
           error == ERROR_WINHTTP_CLIENT_AUTH_CERT_NEEDED;
}

int nx_http_number(const nx_transfer *t, DWORD what, DWORD *out)
{
    DWORD size = sizeof *out;
    return nx_http.WinHttpQueryHeaders(t->request, what | WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_HEADER_NAME_BY_INDEX, out,
                                       &size, WINHTTP_NO_HEADER_INDEX);
}

void nx_http_discard(nx_transfer *t)
{
    if (t->request)
        nx_http.WinHttpCloseHandle(t->request);
    if (t->connection)
        nx_http.WinHttpCloseHandle(t->connection);
    if (t->session)
        nx_http.WinHttpCloseHandle(t->session);
    drop(t);
}
