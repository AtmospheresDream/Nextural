#include "nx_http.h"

#include <stdlib.h>

enum { CONNECT_MS = 10000 };

struct nx_http_calls nx_http;

int nx_http_load(void)
{
    static LONG state;
    HMODULE m;
    if (state)
        return state;
    m = LoadLibraryExW(L"winhttp.dll", NULL, LOAD_LIBRARY_SEARCH_SYSTEM32);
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
    if (!t->session || !nx_http.WinHttpSetTimeouts(t->session, CONNECT_MS, CONNECT_MS, CONNECT_MS, answer_ms) ||
        !set(t->session, WINHTTP_OPTION_RECEIVE_RESPONSE_TIMEOUT, (DWORD)answer_ms) ||
        (!set(t->session, WINHTTP_OPTION_SECURE_PROTOCOLS,
              WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3) &&
         !set(t->session, WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2)))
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
