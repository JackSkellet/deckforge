#!/usr/bin/python3
"""Bounded, app-owned AT-SPI controls. Never reads composer or chat text."""
import json
import os
from pathlib import Path
import re
import resource
import sys
import time

try:
    import gi
    gi.require_version('Atspi', '2.0')
    from gi.repository import Atspi, GLib, Gio
except (ImportError, ValueError):
    if __name__ == '__main__':
        print(json.dumps({'ok': False, 'reason': 'Python GI and AT-SPI support are required', 'invoked': False}))
        sys.exit(0)
    raise

DICTATION = {
    'Dictate': 'idle', 'Starting dictation; click to cancel': 'starting',
    'Preparing dictation': 'preparing', 'Stop dictation': 'recording',
    'Finishing dictation': 'transcribing', 'Retry dictation': 'retry',
}
PANELS = {'bottom': 'Toggle bottom panel', 'review': 'Toggle side panel'}


class Unavailable(Exception):
    pass


class Controls:
    def __init__(self, executable=None, seconds=6):
        self.executable = Path(executable or os.environ.get('CODEX_STREAM_DECK_APP_EXECUTABLE', '/usr/lib/chatgpt/ChatGPT'))
        if not self.executable.is_absolute():
            raise Unavailable('The desktop executable path must be absolute')
        self.executable = self.executable.resolve(strict=True)
        self.deadline = time.monotonic() + seconds
        # libatspi aborts the process for a stale/unreachable bus. Check it with
        # recoverable Gio errors before initializing the native accessibility API.
        address = os.environ.get('AT_SPI_BUS_ADDRESS')
        if not address:
            session = Gio.bus_get_sync(Gio.BusType.SESSION, None)
            address = session.call_sync('org.a11y.Bus', '/org/a11y/bus', 'org.a11y.Bus', 'GetAddress',
                None, GLib.VariantType.new('(s)'), Gio.DBusCallFlags.NONE, 1000, None).unpack()[0]
        connection = Gio.DBusConnection.new_for_address_sync(address,
            Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION,
            None, None)
        connection.close_sync(None)
        os.environ['AT_SPI_BUS_ADDRESS'] = address
        Atspi.init()
        Atspi.set_timeout(250, 1000)
        self.window = None
        self.process = None
        self.invoked = False

    def check_time(self):
        if time.monotonic() > self.deadline:
            raise Unavailable('ChatGPT accessibility timed out')

    def process_identity(self, node):
        pid = node.get_process_id()
        proc = Path('/proc') / str(pid)
        if pid <= 0 or proc.stat().st_uid != os.getuid() or (proc / 'exe').resolve(strict=True) != self.executable:
            raise Unavailable('The accessibility window is not owned by the expected app')
        # Bind the PID to its creation time, so PID reuse cannot transfer control.
        started = (proc / 'stat').read_text().rsplit(')', 1)[1].split()[19]
        return pid, started

    def states(self, node):
        self.check_time()
        node.clear_cache_single()
        return node.get_state_set()

    def showing(self, node):
        state = self.states(node)
        return state.contains(Atspi.StateType.SHOWING) and state.contains(Atspi.StateType.VISIBLE)

    def children(self, node):
        self.check_time()
        count = node.get_child_count()
        if count > 3000:
            raise Unavailable('The accessibility tree is too large to inspect safely')
        children = []
        for index in range(count):
            try:
                child = node.get_child_at_index(index)
            except GLib.Error:
                continue
            if child is not None:
                children.append(child)
        return children

    def window_document(self):
        context = GLib.MainContext.default()
        for _ in range(64):
            if not context.pending():
                break
            context.iteration(False)
        desktop = Atspi.get_desktop(0)
        desktop.clear_cache_single()
        frames = []
        for app in self.children(desktop):
            try:
                identity = self.process_identity(app)
            except (OSError, Unavailable):
                continue
            for frame in self.children(app):
                if frame.get_role() == Atspi.Role.FRAME and self.showing(frame) and self.states(frame).contains(Atspi.StateType.ACTIVE):
                    frames.append((frame, identity))
        if len(frames) != 1:
            raise Unavailable('Open one active ChatGPT window with desktop accessibility available')
        frame, identity = frames[0]
        token = (frame.app.bus_name, frame.path)
        if self.window is not None and (self.window != token or self.process != identity):
            raise Unavailable('The active ChatGPT window changed')
        self.window, self.process = token, identity
        documents = []
        pending = [(frame, 0)]
        visited = 0
        while pending:
            node, depth = pending.pop()
            visited += 1
            if visited > 3000 or depth > 40:
                raise Unavailable('The accessibility tree exceeds the inspection limit')
            if node.get_role() == Atspi.Role.DOCUMENT_WEB:
                if self.showing(node):
                    documents.append(node)
                continue
            pending.extend((child, depth + 1) for child in self.children(node))
        if len(documents) != 1:
            raise Unavailable('ChatGPT does not expose one unambiguous active app page')
        return documents[0]

    def find(self, names, roles=None, root=None):
        roles = roles or {Atspi.Role.PUSH_BUTTON, Atspi.Role.TOGGLE_BUTTON}
        document = self.window_document()
        root = root or document
        if self.process_identity(root) != self.process:
            raise Unavailable('The control belongs to another app process')
        pending = [(root, 0)]
        found = []
        visited = 0
        while pending:
            node, depth = pending.pop()
            visited += 1
            if visited > 3000 or depth > 40:
                raise Unavailable('The accessibility tree exceeds the inspection limit')
            role = node.get_role()
            # Exclude embedded websites, editors and text bodies. Read names only
            # for candidate control roles; never request a text/value interface.
            if node != root and role in {Atspi.Role.DOCUMENT_WEB, Atspi.Role.ENTRY,
                    Atspi.Role.TEXT, Atspi.Role.PASSWORD_TEXT, Atspi.Role.PARAGRAPH}:
                continue
            if role in roles and self.showing(node):
                name = node.get_name() if names is not None else None
                if names is None or name in names:
                    found.append((node, name))
            pending.extend((child, depth + 1) for child in self.children(node))
        return found

    def one(self, names, roles=None):
        matches = self.find(names, roles)
        if len(matches) != 1:
            raise Unavailable('The requested control is missing or ambiguous; English app labels are required')
        return matches[0]

    def invoke(self, node):
        self.window_document()  # Refuse focus/process changes immediately before invoking.
        if not self.showing(node):
            raise Unavailable('The requested control is no longer visible')
        state = self.states(node)
        if not state.contains(Atspi.StateType.ENABLED) or not state.contains(Atspi.StateType.SENSITIVE):
            raise Unavailable('ChatGPT has disabled this control')
        action = node.get_action_iface()
        if action is None:
            raise Unavailable('The control has no accessibility action')
        allowed = {'click', 'press', 'check', 'uncheck', 'toggle', 'activate'}
        if state.contains(Atspi.StateType.HAS_POPUP):
            allowed.add('open')
        if node.get_role() in {Atspi.Role.MENU_ITEM, Atspi.Role.PAGE_TAB}:
            allowed.add('select')
        choices = [i for i in range(action.get_n_actions()) if action.get_action_name(i).lower() in allowed]
        if len(choices) != 1:
            raise Unavailable('The control has no unambiguous accessibility action')
        self.invoked = True
        if not action.do_action(choices[0]):
            raise Unavailable('ChatGPT rejected the accessibility action')

    def dictation_state(self):
        node, name = self.one(DICTATION)
        state = self.states(node)
        return node, DICTATION[name], state.contains(Atspi.StateType.ENABLED) and state.contains(Atspi.StateType.SENSITIVE)

    def dictate(self, operation):
        node, before, enabled = self.dictation_state()
        if operation == 'status':
            return {'ok': True, 'state': before, 'enabled': enabled, 'invoked': False}
        if operation == 'start' and before != 'idle' or operation == 'stop' and before != 'recording':
            raise Unavailable('Dictation is not in the expected state')
        if before not in {'idle', 'recording'}:
            raise Unavailable('Dictation is busy or needs attention in ChatGPT')
        self.invoke(node)
        # Never repeat an invocation after an uncertain result.
        while True:
            time.sleep(.06)
            _, after, _ = self.dictation_state()
            if before == 'idle' and after == 'recording':
                return {'ok': True, 'state': after, 'invoked': True, 'action': 'start'}
            if before == 'recording' and after in {'transcribing', 'idle'}:
                return {'ok': True, 'state': after, 'invoked': True, 'action': 'stop'}
            if after == 'retry':
                raise Unavailable('Dictation needs a retry in ChatGPT')
            self.check_time()

    def panel(self, target):
        if target in {'terminal', 'files', 'browser'}:
            return self.destination(target)
        if target not in PANELS:
            raise Unavailable('This panel destination has no Linux accessibility route yet')
        name = PANELS[target]
        node, _ = self.one({name}, {Atspi.Role.TOGGLE_BUTTON})
        before = self.states(node).contains(Atspi.StateType.PRESSED)
        self.invoke(node)
        while True:
            time.sleep(.06)
            node, _ = self.one({name}, {Atspi.Role.TOGGLE_BUTTON})
            after = self.states(node).contains(Atspi.StateType.PRESSED)
            if after != before:
                return {'ok': True, 'state': 'open' if after else 'closed', 'invoked': True, 'action': target}
            self.check_time()

    def controlled(self, node):
        targets = []
        for relation in node.get_relation_set():
            if relation.get_relation_type() == Atspi.RelationType.CONTROLLER_FOR:
                targets.extend(relation.get_target(i) for i in range(relation.get_n_targets()))
        return targets

    def selected_tabs(self):
        selected = {}
        for node, _ in self.find(None, {Atspi.Role.PAGE_TAB}):
            if self.states(node).contains(Atspi.StateType.SELECTED):
                panels = [p for p in self.controlled(node) if self.showing(p)]
                if len(panels) == 1:
                    def element_id(element):
                        attributes = element.get_attributes()
                        return attributes.get('id') or attributes.get('html-id') or element.get_accessible_id()
                    tab_id, panel_id = element_id(node), element_id(panels[0])
                    if tab_id and panel_id and tab_id.startswith('app-shell-tab-') and panel_id.startswith('app-shell-tab-panel-'):
                        selected[tab_id] = panel_id
        return selected

    def menu_label(self, item, label):
        name = item.get_name()
        if name == label:
            return True
        if name.startswith(label + ' '):
            shortcut = re.split(r'[+\s]+', name[len(label):].strip())
            modifiers = {'ctrl', 'control', 'alt', 'shift', 'super', 'meta'}
            keys = {'enter', 'return', 'tab', 'space', 'backspace', 'delete', 'home', 'end',
                    'pageup', 'pagedown', 'arrowleft', 'arrowright', 'arrowup', 'arrowdown'}
            if len(shortcut) >= 2 and all(part.lower() in modifiers for part in shortcut[:-1]) and (
                    re.fullmatch(r'[A-Za-z0-9]|F(?:[1-9]|1[0-9]|2[0-4])', shortcut[-1]) or shortcut[-1].lower() in keys):
                return True
        # A shortcut suffix is part of Chromium's synthesized menuitem name.
        # Match its exact visible label child inside this controlled menu only.
        pending = [(item, 0)]
        visited = 0
        while pending:
            node, depth = pending.pop()
            visited += 1
            if visited > 40 or depth > 5:
                return False
            if node != item and node.get_role() in {Atspi.Role.STATIC, Atspi.Role.LABEL, Atspi.Role.TEXT} and node.get_name() == label:
                return True
            pending.extend((child, depth + 1) for child in self.children(node))
        return False

    def destination(self, target):
        panel = 'review' if target == 'browser' else 'bottom'
        trigger_name = 'Open side panel tab' if target == 'browser' else 'Open bottom panel tab'
        toggler, _ = self.one({PANELS[panel]}, {Atspi.Role.TOGGLE_BUTTON})
        if not self.states(toggler).contains(Atspi.StateType.PRESSED):
            self.panel(panel)
        trigger, _ = self.one({trigger_name})
        if not self.states(trigger).contains(Atspi.StateType.HAS_POPUP):
            raise Unavailable('This launcher has no selectable destination menu')
        before = self.selected_tabs()
        self.invoke(trigger)
        # A source-defined single-action launcher can directly create a tab.
        # Without a typed outcome we cannot assume that sole action is requested.
        while True:
            time.sleep(.05)
            trigger, _ = self.one({trigger_name})
            menus = [node for node in self.controlled(trigger)
                     if node.get_role() in {Atspi.Role.MENU, Atspi.Role.POPUP_MENU} and self.showing(node)]
            if self.states(trigger).contains(Atspi.StateType.EXPANDED) and len(menus) == 1:
                break
            self.check_time()
        label = {'terminal': 'Terminal', 'files': 'Files', 'browser': 'Browser'}[target]
        choices = [item for item, _ in self.find(None, {Atspi.Role.MENU_ITEM}, root=menus[0]) if self.menu_label(item, label)]
        if len(choices) != 1:
            raise Unavailable('This destination is not available in the current panel menu')
        self.invoke(choices[0])
        while True:
            time.sleep(.06)
            trigger, _ = self.one({trigger_name})
            if not self.states(trigger).contains(Atspi.StateType.EXPANDED):
                after = self.selected_tabs()
                if after and after != before:
                    return {'ok': True, 'state': 'selected', 'action': target, 'invoked': True, 'confirmation': 'tab-transition'}
                if target == 'files' and after:
                    # Files is a singleton; an already selected file browser can
                    # remain unchanged. Report the menu dispatch evidence only.
                    return {'ok': True, 'state': 'dispatched', 'action': target, 'invoked': True, 'confirmation': 'menu-dispatched'}
            self.check_time()


def main():
    controls = None
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    try:
        request = json.loads(sys.stdin.read(4096))
        operation = request.get('operation')
        if operation not in {'dictate', 'start', 'stop', 'status', 'panel'}:
            raise Unavailable('Unknown desktop control')
        controls = Controls()
        result = controls.panel(request.get('target')) if operation == 'panel' else controls.dictate(operation)
    except Unavailable as error:
        result = {'ok': False, 'reason': str(error), 'invoked': bool(controls and controls.invoked)}
    except Exception:
        result = {'ok': False, 'reason': 'ChatGPT desktop accessibility is unavailable', 'invoked': bool(controls and controls.invoked)}
    print(json.dumps(result))


if __name__ == '__main__':
    main()
