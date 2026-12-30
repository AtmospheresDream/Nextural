static HWND pane, child;
static int controls;
static WNDPROC original;
static ULONGLONG fitted;
static int wide, tall;

static struct {
    __typeof__(&CallWindowProcA) CallWindowProcA;
    __typeof__(&FindWindowExA) FindWindowExA;
    __typeof__(&GetFocus) GetFocus;
    __typeof__(&GetParent) GetParent;
    __typeof__(&GetWindowThreadProcessId) GetWindowThreadProcessId;
    __typeof__(&IsWindowVisible) IsWindowVisible;
    __typeof__(&SetParent) SetParent;
} host;

static int window_functions(void)
{
    static const char *const names[] = {"CallWindowProcA", "FindWindowExA", "GetFocus", "GetParent",
                                        "GetWindowThreadProcessId", "IsWindowVisible", "SetParent"};
    HMODULE lib = GetModuleHandleW(L"user32.dll");
    nx_fn found[NX_COUNT(names)];
    if (sizeof found != sizeof host)
        return 0;
    if (!lib)
        return 0;
    for (size_t i = 0; i < NX_COUNT(names); ++i) {
        found[i] = (nx_fn)GetProcAddress(lib, names[i]);
        if (!found[i])
            return 0;
    }
    memcpy(&host, found, sizeof host);
    return 1;
}

static void control(int play)
{
    if (play == controls)
        return;
    controls = play;
    if (play)
        SetFocus(child);
    host.CallWindowProcA(original, child, WM_ACTIVATE, play ? WA_ACTIVE : WA_INACTIVE, 0);
    if (!play)
        ClipCursor(NULL);
}

static LRESULT CALLBACK inside(HWND window, UINT msg, WPARAM w, LPARAM l)
{
    if (msg == WM_KILLFOCUS)
        control(0);
    if (msg == WM_LBUTTONDOWN && !controls) {
        control(1);
        return 0;
    }
    if ((msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN) && w == VK_F10) {
        control(0);
        SetFocus(host.GetParent(pane));
        return 0;
    }
    if (msg == WM_ACTIVATE)
        return 0;
    if (!controls && ((msg >= WM_MOUSEFIRST && msg <= WM_MOUSELAST) || msg == WM_INPUT ||
                      (msg >= WM_KEYFIRST && msg <= WM_KEYLAST)))
        return DefWindowProcA(window, msg, w, l);
    return host.CallWindowProcA(original, window, msg, w, l);
}

static BOOL WINAPI point(int x, int y) { return !controls || SetCursorPos(x, y); }
static BOOL WINAPI clip(const RECT *area) { return ClipCursor(controls ? area : NULL); }
static BOOL WINAPI show(HWND window, int how)
{
    return window == child ? ShowWindow(window, SW_SHOWNOACTIVATE) : ShowWindow(window, how);
}

static BOOL WINAPI place(HWND window, HWND after, int x, int y, int w, int h, UINT flags)
{
    return window == child || SetWindowPos(window, after, x, y, w, h, flags);
}

static LONG WINAPI style(HWND window, int key, LONG value)
{
    if (window == child && key == GWL_STYLE)
        return GetWindowLongA(window, key);
    return SetWindowLongA(window, key, value);
}

static void quarry_window(void)
{
    wchar_t value[32];
    DWORD n = GetEnvironmentVariableW(L"QUARRY_WIN32", value, NX_COUNT(value));
    RECT box;
    HWND window, parent;
    LONG flags, ex;
    if (!n || n >= NX_COUNT(value) || !GetEnvironmentVariableW(L"NEXTURAL_RUN", NULL, 0))
        return;
    parent = (HWND)(uintptr_t)wcstoul(value, NULL, 10);
    if (!parent || !GetClientRect(parent, &box) || !window_functions())
        return;
    window = host.FindWindowExA(parent, NULL, "xwinWindow", NULL);
    if (!window || host.GetWindowThreadProcessId(window, NULL) != GetCurrentThreadId()) {
        window = NULL;
        while ((window = host.FindWindowExA(NULL, window, "xwinWindow", NULL)) != NULL)
            if (host.GetWindowThreadProcessId(window, NULL) == GetCurrentThreadId())
                break;
    }
    if (!window)
        return;
    original = (WNDPROC)SetWindowLongPtrA(window, GWLP_WNDPROC, (LONG_PTR)inside);
    if (!original)
        return;
    flags = GetWindowLongA(window, GWL_STYLE);
    ex = GetWindowLongA(window, GWL_EXSTYLE);
    ShowWindow(window, SW_HIDE);
    SetWindowLongA(window, GWL_STYLE, WS_CHILD | WS_CLIPSIBLINGS);
    SetWindowLongA(window, GWL_EXSTYLE, WS_EX_NOPARENTNOTIFY);
    host.SetParent(window, parent);
    if (host.GetParent(window) != parent) {
        SetWindowLongA(window, GWL_STYLE, flags);
        SetWindowLongA(window, GWL_EXSTYLE, ex);
        SetWindowLongPtrA(window, GWLP_WNDPROC, (LONG_PTR)original);
        ShowWindow(window, SW_SHOW);
        return;
    }
    child = window;
    pane = parent;
    wide = box.right;
    tall = box.bottom;
    SetWindowPos(child, NULL, 0, 0, wide, tall, SWP_SHOWWINDOW | SWP_FRAMECHANGED | SWP_NOACTIVATE);
    SetFocus(host.GetParent(pane));
    nx_swap_import("ShowWindow", (nx_fn)show);
    nx_swap_import("SetWindowPos", (nx_fn)place);
    nx_swap_import("SetWindowLongA", (nx_fn)style);
    nx_swap_import("SetCursorPos", (nx_fn)point);
    nx_swap_import("ClipCursor", (nx_fn)clip);
    const uint8_t *inactive = (const uint8_t *)(uintptr_t)nx_addr_of("window.inactive");
    if (inactive && *inactive)
        host.CallWindowProcA(original, child, WM_ACTIVATE, WA_ACTIVE, 0);
}

static void fit_child(ULONGLONG now)
{
    RECT box;
    if (!child || now - fitted < 40)
        return;
    fitted = now;
    if (controls && (host.GetFocus() != child || !host.IsWindowVisible(child)))
        control(0);
    if (host.IsWindowVisible(pane) && !host.IsWindowVisible(child))
        ShowWindow(child, SW_SHOWNOACTIVATE);
    if (GetClientRect(pane, &box) && box.right && box.bottom && (wide != box.right || tall != box.bottom)) {
        wide = box.right;
        tall = box.bottom;
        SetWindowPos(child, NULL, 0, 0, wide, tall, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}
