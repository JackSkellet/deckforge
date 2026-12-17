// Scoped file chooser/drop adapter. WebKit owns file access; native selections
// supply paths, which are bound to the browser's actual FileList.
(() => {
  const local = view => view.origin === __ORIGIN__ &&
    (view.location.protocol + '//' + view.location.host === __ORIGIN__ || /^about:(blank|srcdoc)(#.*)?$/.test(view.location.href));
  if (!local(window)) return;
  const root = window.top;
  try { if (!local(root)) return; } catch { return; }
  const installed = Symbol.for('deckforge.fileChooser.installed');
  if (window[installed]) return;
  Object.defineProperty(window, installed, {value: true});
  const key = '__deckforgeFileChooser';
  if (!root[key]) {
    const shadows = new WeakMap(), values = new WeakMap(), requests = new Map(), drops = new WeakMap(), watched = new WeakSet(), dropSelections = new WeakMap();
    const filePaths = new WeakMap();
    let pending, activeDrop, customDrop, click = 0;
    const remember = (input, record) => {
      values.set(input, {...record, awaiting: false, ...snapshot(input)});
      if (!record.directory) [...input.files].forEach((file, i) => filePaths.set(file, record.paths[i]));
    };
    const snapshot = input => ({files: input.files, first: input.files?.[0], count: input.files?.length});
    const same = (record, input) => record.files === input.files && record.first === input.files?.[0] && record.count === input.files?.length;
    const matches = (record, input) => record.directory
      ? input.webkitdirectory === true && record.paths.length === 1
      : input.files?.length > 0 && input.files.length <= record.paths.length &&
        [...input.files].every((file, i) => file.name === record.paths[i].split('/').pop());
    const watch = input => {
      if (watched.has(input)) return;
      watched.add(input);
      input.addEventListener('drop', event => {
        if (!event.isTrusted) return;
        const record = drops.get(input);
        if (record?.seen) drops.delete(input);
        else if (record) {
          record.seen = true;
          if (record.chooser) {
            const view = input.ownerDocument.defaultView;
            const finish = () => {
              if (event.defaultPrevented || drops.get(input) !== record || !input.isConnected ||
                  input.disabled || input.type !== 'file' || (input.webkitdirectory === true) !== record.directory) return;
              // Run after the input's and existing window handlers, honoring
              // their veto before suppressing WebKit's file-navigation fallback.
              event.preventDefault();
              dropSelections.set(input, record.id);
              try { input.showPicker(); } catch { dropSelections.delete(input); }
            };
            view.addEventListener('drop', finish, {once: true});
            setTimeout(() => view.removeEventListener('drop', finish), 0);
          }
        }
      }, true);
      const changed = event => {
        if (!event.isTrusted) return;
        const drop = drops.get(input), current = values.get(input);
        if (drop?.seen) {
          drops.delete(input);
          if (matches(drop, input)) remember(input, drop);
          else values.delete(input);
        } else if (current?.awaiting) {
          if (matches(current, input)) remember(input, current);
          else values.delete(input);
        } else if (current && !same(current, input)) values.delete(input);
      };
      input.addEventListener('input', changed, true);
      input.addEventListener('change', changed, true);
    };
    const target = (doc, x, y, depth = 0) => {
      if (depth > 16) return null;
      let element = doc.elementFromPoint(x, y);
      for (;;) {
        const shadow = element && (element.shadowRoot || shadows.get(element));
        if (!shadow) break;
        if (++depth > 16) return null;
        const inner = shadow.elementFromPoint(x, y);
        if (!inner || inner === element) break;
        element = inner;
      }
      if (element?.tagName === 'IFRAME') {
        try {
          const frame = element.contentWindow, rect = element.getBoundingClientRect();
          if (!local(frame) || !rect.width || !rect.height) return null;
          return target(element.contentDocument, (x - rect.left) * element.offsetWidth / rect.width - element.clientLeft,
            (y - rect.top) * element.offsetHeight / rect.height - element.clientTop, depth + 1);
        } catch { return null; }
      }
      if (element?.tagName === 'INPUT' && element.type === 'file' && element.disabled) return null;
      return element;

    };
    // Native calls arrive from a separate WebKit script world after its origin
    // check. A temporary DOM node carries the synchronous request/result across
    // worlds. Use the DOM event target, not a cross-world JavaScript object
    // in CustomEvent.detail, so no isolated-world prototypes are exposed.
    const capability = __CAPABILITY__;
    const uuid = crypto.randomUUID.bind(crypto);
    const addListener = Function.call.bind(EventTarget.prototype.addEventListener);
    const getAttribute = Function.call.bind(Element.prototype.getAttribute);
    const setAttribute = Function.call.bind(Element.prototype.setAttribute);
    const removeAttribute = Function.call.bind(Element.prototype.removeAttribute);
    const stop = Function.call.bind(Event.prototype.stopImmediatePropagation);
    const eventTarget = Function.call.bind(Object.getOwnPropertyDescriptor(Event.prototype, 'target').get);
    const parse = JSON.parse, stringify = JSON.stringify, isArray = Array.isArray;
    const schedule = root.setTimeout.bind(root);
    const dispatch = event => {
      const box = eventTarget(event);
      let source;
      try { source = getAttribute(box, 'request'); } catch { return; }
      if (!source) return;
      removeAttribute(box, 'request');
      let request;
      try { request = parse(source); } catch { return; }
      if (!request || request.capability !== capability || !isArray(request.args)) return;
      const method = commands[request.method];
      if (!method) return;
      stop(event);
      const result = method(...request.args);
      setAttribute(box, 'response', stringify(result ?? null));
    };
    const listen = () => addListener(root, 'deckforge-file-request', dispatch, true);
    const methods = {
      listen,
      rememberShadow(host, shadow) { if (shadow?.host === host) shadows.set(host, shadow); },
      track(input) {
        if (!input.isConnected || input.type !== 'file' || input.disabled) return;
        try { if (!local(input.ownerDocument.defaultView)) return; } catch { return; }
        listen(); watch(input); drops.delete(input); pending = input;
        const stamp = ++click;
        // WebKit dispatches the native chooser asynchronously. A failed or
        // suppressed request must never authorize a later frame's chooser.
        schedule(() => methods.cancelClick(input, stamp), 100);
        return stamp;
      },
      beginDrop(x, y) {
        activeDrop = customDrop = null;
        const element = target(root.document, x, y);
        if (!element) return null;
        const input = element.tagName === 'INPUT' && element.type === 'file' ? element : null;
        if (input) watch(input);
        const id = uuid(), record = {element, input, directory: input?.webkitdirectory === true, drop: true};
        requests.set(id, record);
        schedule(() => requests.delete(id), 5000);
        return id;
      },
      completeDrop(id, paths) {
        const request = requests.get(id); requests.delete(id);
        const input = request?.input;
        if (request?.drop && !input && request.element?.isConnected) {
          activeDrop = {id, element: request.element, document: request.element.ownerDocument};
          schedule(() => { if (activeDrop?.id === id) activeDrop = null; }, 5000);
          return true;
        }
        if (!request?.drop || !input?.isConnected || input.type !== 'file' || input.disabled || (input.webkitdirectory === true) !== request.directory) return false;
        if (!input.multiple && paths.length !== 1) return false;
        const record = {id, paths, directory: request.directory, seen: false,
          chooser: request.directory || input.getRootNode() !== input.ownerDocument};
        drops.set(input, record);
        schedule(() => { if (drops.get(input)?.id === id) drops.delete(input); }, 5000);
        return true;
      },
      drop(event) {
        const record = activeDrop, view = event.target?.ownerDocument?.defaultView;
        if (!event.isTrusted || !record || !view || record.document !== view.document ||
            !record.element.isConnected || target(view.document, event.clientX, event.clientY) !== record.element ||
            typeof view.HTMLInputElement.prototype.showPicker !== 'function') return;
        activeDrop = null; customDrop = record;
        // WebKitGTK disables DataTransfer disk-file access. The one-use native
        // drop token authorizes a browser chooser for exactly the dropped paths.
        // WebKit creates the real Files; no file contents are read/faked in JS.
        event.preventDefault(); event.stopImmediatePropagation();
        const input = view.document.createElement('input');
        input.type = 'file'; input.multiple = true; input.style.display = 'none';
        const cleanup = () => { if (customDrop === record) customDrop = null; adapter.clear(input); input.remove(); };
        const init = {bubbles: true, cancelable: true, composed: event.composed, view,
          button: event.button, buttons: event.buttons,
          clientX: event.clientX, clientY: event.clientY, screenX: event.screenX, screenY: event.screenY,
          ctrlKey: event.ctrlKey, shiftKey: event.shiftKey, altKey: event.altKey, metaKey: event.metaKey};
        input.addEventListener('change', () => {
          try {
            if (customDrop !== record || !input.files.length || !record.element.isConnected || record.element.ownerDocument !== record.document) return;
            const transfer = new view.DataTransfer();
            for (const file of input.files) transfer.items.add(file);
            transfer.effectAllowed = 'copy'; transfer.dropEffect = 'copy';
            // The replay is intentionally untrusted. Preserve browser-created
            // File objects and leave the plugin's own handler in control.
            record.element.dispatchEvent(new view.DragEvent('drop', {...init, dataTransfer: transfer}));
          } finally { cleanup(); }
        }, {once: true});
        input.addEventListener('cancel', cleanup, {once: true});
        view.document.body.append(input);
        dropSelections.set(input, record.id);
        try { input.showPicker(); } catch { cleanup(); }
        setTimeout(cleanup, 5000);
      },
      assigned(input) {
        if (input.type !== 'file' || input.webkitdirectory || !input.files?.length) return;
        const paths = [...input.files].map(file => filePaths.get(file));
        if (paths.every(path => typeof path === 'string')) values.set(input, {paths, directory: false, ...snapshot(input)});
      },
      begin() {
        if (!pending) return null;
        if (!pending.isConnected || pending.disabled || pending.type !== 'file') { pending = null; return {cancelled: true}; }
        const id = uuid(), directory = pending.webkitdirectory === true;
        const drop_id = dropSelections.get(pending); dropSelections.delete(pending);
        requests.set(id, {input: pending, directory}); pending = null;
        return {id, directory, drop_id};
      },
      complete(id, paths) {
        const request = requests.get(id); requests.delete(id);
        const input = request?.input;
        if (!input?.isConnected || input.type !== 'file' || (input.webkitdirectory === true) !== request.directory) return false;
        if (paths !== null) values.set(input, {paths, directory: request.directory, awaiting: true});
        return true;
      },
      paths(input) { const record = values.get(input); return record && !record.awaiting && same(record, input) ? record : null; },
      cancelClick(input, stamp) { if (pending === input && stamp === click) { pending = null; dropSelections.delete(input); } },
      clear(input) {
        values.delete(input);
        drops.delete(input);
        dropSelections.delete(input);
        for (const [id, request] of requests) if (request.input === input) requests.delete(id);
      }
    };
    const {begin, complete, beginDrop, completeDrop, ...publicMethods} = methods;
    const commands = Object.assign(Object.create(null), {begin, complete, beginDrop, completeDrop});
    Object.defineProperty(root, key, {value: Object.freeze(publicMethods)});
    listen();
  }
  const adapter = root[key], proto = HTMLInputElement.prototype;
  const value = Object.getOwnPropertyDescriptor(proto, 'value');
  Object.defineProperty(proto, 'value', {...value,
    get() {
      const native = value.get.call(this), selected = adapter.paths(this);
      return this.type === 'file' && selected?.paths.length &&
        (this.webkitdirectory === true) === selected.directory && (native || selected.directory)
        ? encodeURI(selected.paths[0]) : native;
    },
    set(next) { value.set.call(this, next); adapter.clear(this); }
  });
  const files = Object.getOwnPropertyDescriptor(proto, 'files');
  Object.defineProperty(proto, 'files', {...files,
    set(next) { files.set.call(this, next); adapter.clear(this); adapter.assigned(this); }
  });
  for (const key of ['type', 'webkitdirectory']) {
    const property = Object.getOwnPropertyDescriptor(proto, key);
    if (!property?.set) continue;
    Object.defineProperty(proto, key, {...property,
      set(next) {
        const previous = property.get.call(this);
        property.set.call(this, next);
        if (property.get.call(this) !== previous) adapter.clear(this);
      }
    });
  }
  for (const name of ['click', 'showPicker']) {
    const original = proto[name];
    if (!original) continue;
    proto[name] = function(...args) {
      const stamp = adapter.track(this);
      try { return original.apply(this, args); }
      catch (error) { adapter.cancelClick(this, stamp); throw error; }
    };
  }
  const handlers = {
    click: event => {
      const input = event.composedPath().find(node => node instanceof HTMLInputElement && node.type === 'file');
      if (input && (event.isTrusted || navigator.userActivation?.isActive)) {
        const stamp = adapter.track(input);
        // A canceled click did not request a picker. Do not leave that candidate
        // behind for a later chooser opened by a different, possibly remote frame.
        setTimeout(() => { if (event.defaultPrevented) adapter.cancelClick(input, stamp); }, 0);
      }
    },
    dragover: event => {
      // WebKit's shadow-tree and folder drop paths do not populate these inputs.
      // Use a native-drop-authorized chooser instead of constructing File data.
      const input = event.composedPath().find(node => node instanceof HTMLInputElement && node.type === 'file' && !node.disabled);
      if (event.isTrusted && input && (input.webkitdirectory || input.getRootNode() !== document) &&
          [...event.dataTransfer.types].some(type => type === 'Files' || type === 'text/uri-list')) {
        event.preventDefault(); event.dataTransfer.dropEffect = 'copy';
      }
    },
    reset: event => {
      // Preserve the inner target before closed-root event retargeting. A
      // cancelled reset leaves the selection intact.
      const form = event.target;
      queueMicrotask(() => { if (!event.defaultPrevented) for (const input of form.elements || []) adapter.clear(input); });
    },
  };
  const dropHandler = event => adapter.drop(event);
  const watchRoot = scope => {
    if (scope === document) window.addEventListener('drop', dropHandler, true);
    // Reusing handlers lets addEventListener deduplicate normal calls, while
    // also restoring listeners removed by document.open/write.
    for (const [type, handler] of Object.entries(handlers)) scope.addEventListener(type, handler, true);
  };
  watchRoot(document);
  for (const name of ['open', 'write', 'writeln', 'close']) {
    const property = Object.getOwnPropertyDescriptor(Document.prototype, name);
    if (typeof property?.value !== 'function') continue;
    Object.defineProperty(Document.prototype, name, {...property, value: function(...args) {
      const own = this === document;
      try { return property.value.apply(this, args); }
      finally {
        if (own && local(window)) { watchRoot(document); adapter.listen(); }
      }
    }});
  }
  // Closed roots retarget clicks at their host. Listen inside roots created by
  // this private page, without changing their mode or exposing them on the host.
  const attach = Object.getOwnPropertyDescriptor(Element.prototype, 'attachShadow');
  if (attach?.value) Object.defineProperty(Element.prototype, 'attachShadow', {...attach,
    value: function(...args) {
      const shadow = attach.value.apply(this, args);
      adapter.rememberShadow(this, shadow);
      watchRoot(shadow);
      return shadow;
    }
  });
})();
