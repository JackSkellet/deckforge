"""Pointer input for owned test windows on the runner's private Xvfb only."""
import ctypes
import os
import sys
import time


class Pointer:
    def __init__(self):
        assert os.environ.get('DECKFORGE_TEST_XVFB_DISPLAY') == os.environ.get('DISPLAY') and os.environ.get('DISPLAY'), 'Private Xvfb marker required'
        self.x11 = ctypes.CDLL('libX11.so.6')
        self.xtest = ctypes.CDLL('libXtst.so.6')
        pointer = ctypes.c_void_p
        self.x11.XOpenDisplay.argtypes = [ctypes.c_char_p]; self.x11.XOpenDisplay.restype = pointer
        self.x11.XSync.argtypes = [pointer, ctypes.c_int]
        self.x11.XCloseDisplay.argtypes = [pointer]
        self.xtest.XTestFakeMotionEvent.argtypes = [pointer, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_ulong]
        self.xtest.XTestFakeButtonEvent.argtypes = [pointer, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]
        self.display = self.x11.XOpenDisplay(os.environ['DECKFORGE_TEST_XVFB_DISPLAY'].encode())
        assert self.display
        self.pressed = False

    def move(self, x, y):
        self.xtest.XTestFakeMotionEvent(self.display, -1, x, y, 0)
        self.x11.XSync(self.display, 0)

    def button(self, pressed):
        self.xtest.XTestFakeButtonEvent(self.display, 1, int(pressed), 0)
        self.x11.XSync(self.display, 0)
        self.pressed = pressed

    def __enter__(self):
        return self

    def __exit__(self, *_):
        if self.pressed:
            self.button(False)
        self.x11.XCloseDisplay(self.display)


if __name__ == '__main__':
    with Pointer() as pointer:
        pointer.move(*map(int, sys.argv[1:3])); time.sleep(.1)
        pointer.button(True); time.sleep(.1); pointer.button(False)
