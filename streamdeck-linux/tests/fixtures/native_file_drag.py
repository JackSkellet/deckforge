#!/usr/bin/env python3
"""Owned GTK drag source; pointer events are restricted to the test's private Xvfb."""
import json
import os
from pathlib import Path
import sys
import threading
import time
import gi
from private_pointer import Pointer
gi.require_version('Gtk', '3.0')
gi.require_version('Gdk', '3.0')
from gi.repository import Gdk, GLib, Gtk

assert os.environ.get('DECKFORGE_TEST_XVFB_DISPLAY') == os.environ.get('DISPLAY') and os.environ.get('DISPLAY'), 'Private Xvfb marker required'
paths = [Path(p).resolve(strict=True) for p in json.loads(sys.argv[1])]
destination = tuple(map(int, sys.argv[2:4]))
window = Gtk.Window(title='Owned file drag source')
window.set_default_size(160, 140)
window.move(10, 10)
source = Gtk.EventBox()
source.add(Gtk.Label(label='Owned fixture files'))
window.add(source)
source.drag_source_set(Gdk.ModifierType.BUTTON1_MASK, [Gtk.TargetEntry.new('text/uri-list', 0, 0)], Gdk.DragAction.COPY)
source.connect('drag-data-get', lambda _w, _c, selection, _i, _t: selection.set_uris([p.as_uri() for p in paths]))
finished = threading.Event()
source.connect('drag-end', lambda _w, context: (print('Owned drag ended with action', int(context.get_selected_action()), flush=True), finished.set(), GLib.timeout_add(250, Gtk.main_quit)))
window.show_all()


def drag():
    with Pointer() as pointer:
        time.sleep(.25)
        start = (90, 80)
        pointer.move(*start)
        pointer.button(True)
        time.sleep(.15)
        for step in range(1, 21):
            point = tuple(round(a + (b-a)*step/20) for a,b in zip(start,destination))
            pointer.move(*point)
            time.sleep(.04)
        time.sleep(.25)
        pointer.button(False)


thread = threading.Thread(target=drag)
thread.start()
GLib.timeout_add_seconds(8, Gtk.main_quit)
Gtk.main()
thread.join(timeout=3)
window.destroy()
assert finished.is_set(), 'Native GTK drag did not complete'
