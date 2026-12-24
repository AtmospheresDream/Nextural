#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <poll.h>
#include <stdio.h>
#include <string.h>

static int offer(Display *d, Window w, Atom clipboard, Atom utf8, const char *text)
{
    struct pollfd ready = {.fd = ConnectionNumber(d), .events = POLLIN};
    Atom targets = XInternAtom(d, "TARGETS", False), kinds[2] = {targets, utf8};
    XEvent e;
    XSetSelectionOwner(d, clipboard, w, CurrentTime);
    XFlush(d);
    while (XPending(d) || poll(&ready, 1, 60000) > 0) {
        XNextEvent(d, &e);
        if (e.type == SelectionClear)
            break;
        if (e.type != SelectionRequest)
            continue;
        XSelectionRequestEvent *r = &e.xselectionrequest;
        XEvent answer = {.xselection = {.type = SelectionNotify, .requestor = r->requestor,
                                        .selection = r->selection, .target = r->target,
                                        .property = r->property, .time = r->time}};
        if (r->target == targets)
            XChangeProperty(d, r->requestor, r->property, XA_ATOM, 32, PropModeReplace,
                            (const unsigned char *)kinds, 2);
        else if (r->target == utf8)
            XChangeProperty(d, r->requestor, r->property, utf8, 8, PropModeReplace,
                            (const unsigned char *)text, (int)strlen(text));
        else
            answer.xselection.property = None;
        XSendEvent(d, r->requestor, False, 0, &answer);
        XFlush(d);
    }
    return 0;
}

int main(int argc, char **argv)
{
    Display *d = XOpenDisplay(NULL);
    if (!d) {
        fputs("clip: cannot open display\n", stderr);
        return 1;
    }
    Window w = XCreateSimpleWindow(d, DefaultRootWindow(d), 0, 0, 1, 1, 0, 0, 0);
    Atom clipboard = XInternAtom(d, "CLIPBOARD", False), into = XInternAtom(d, "NX_CLIP", False),
         utf8 = XInternAtom(d, "UTF8_STRING", False);
    if (argc > 1)
        return offer(d, w, clipboard, utf8, argv[1]);
    XConvertSelection(d, clipboard, utf8, into, w, CurrentTime);
    XFlush(d);
    struct pollfd ready = {.fd = ConnectionNumber(d), .events = POLLIN};
    XEvent e;
    do {
        if (!XPending(d) && poll(&ready, 1, 5000) <= 0) {
            fputs("clip: no answer from the clipboard owner\n", stderr);
            return 1;
        }
        XNextEvent(d, &e);
    } while (e.type != SelectionNotify);
    Atom type;
    int format;
    unsigned long n, rest;
    unsigned char *text = NULL;
    if (e.xselection.property == None ||
        XGetWindowProperty(d, w, into, 0, 256, True, AnyPropertyType, &type, &format, &n, &rest, &text) ||
        format != 8 || !n) {
        fputs("clip: clipboard holds no text\n", stderr);
        return 1;
    }
    printf("%s\n", text);
    XCloseDisplay(d);
    return 0;
}
