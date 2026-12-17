/* libwayland 1.22 (Ubuntu 24.04) lacks wl_display_create_queue_with_name (added in 1.23).
 * The name is only a debugging label, so forward to wl_display_create_queue. */
struct wl_display; struct wl_event_queue;
struct wl_event_queue *wl_display_create_queue(struct wl_display *display);
struct wl_event_queue *wl_display_create_queue_with_name(struct wl_display *display, const char *name)
{
    (void)name;
    return wl_display_create_queue(display);
}
