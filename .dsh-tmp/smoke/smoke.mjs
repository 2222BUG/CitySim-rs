/**
 * Functional smoke test for D:\AIWORK\CITYSIM\dsh-compact-view\client.js.
 *
 * Loads the real client bundle under jsdom + React 18, mounts the registered
 * Conversation View, asserts rendering from mocked token-meter projections, and
 * exercises both compaction paths (remote command channel and session command
 * fallback), including the failure path and the live locale switch.
 */
import fs from 'node:fs';
import { createRequire } from 'node:module';
import { JSDOM } from 'jsdom';

const require = createRequire(import.meta.url);
const React = require('react');
const { createRoot } = require('react-dom/client');
const act = React.act || require('react-dom/test-utils').act;

globalThis.IS_REACT_ACT_ENVIRONMENT = true;

const dom = new JSDOM('<!doctype html><html><body><div id="root"></div></body></html>', {
  url: 'http://127.0.0.1:1241/',
  pretendToBeVisual: true
});
globalThis.window = dom.window;
globalThis.document = dom.window.document;
globalThis.MouseEvent = dom.window.MouseEvent;

const clientPath = 'D:/AIWORK/CITYSIM/dsh-compact-view/client.js';
const code = fs.readFileSync(clientPath, 'utf8');

let loaderConfig;
dom.window.__ModuleLoader__ = {
  load(config) {
    loaderConfig = config;
  }
};
(0, eval)(code);

if (!loaderConfig || loaderConfig.id !== 'dsh-compact-view') {
  throw new Error('module loader did not receive the expected bundle id');
}

const failures = [];
function check(name, condition, extra) {
  if (condition) {
    console.log('PASS ' + name);
  } else {
    failures.push(name + (extra ? ' -> ' + extra : ''));
    console.log('FAIL ' + name + (extra ? ' -> ' + extra : ''));
  }
}

function makeHarness(overrides = {}) {
  const dicts = {};
  const listeners = new Set();
  const state = { lang: 'zh', revision: 1 };
  const remoteCalls = [];
  const sessionCalls = [];
  const registrations = [];

  // The real LocaleRuntime keeps one frozen snapshot reference between
  // changes (asserted in dsh-client-locale/src/client/index.ts:194,228), so the
  // mock must be reference-stable or useSyncExternalStore loops forever.
  let snapshot = Object.freeze({ active: 'zh', locales: ['en', 'zh'], revision: state.revision });
  function publish() {
    snapshot = Object.freeze({ active: state.lang, locales: ['en', 'zh'], revision: ++state.revision });
    for (const fn of listeners) fn();
  }

  const locale = {
    register(ns, lang, dict) {
      dicts[lang] = dict;
      publish();
      return () => {
        delete dicts[lang];
        publish();
      };
    },
    bind() {
      return (key) => {
        const dict = dicts[state.lang] || dicts.en || {};
        return key in dict ? dict[key] : key;
      };
    },
    subscribe(fn) {
      listeners.add(fn);
      return () => listeners.delete(fn);
    },
    getSnapshot() {
      return snapshot;
    }
  };

  const ctx = {
    locale,
    slots: {
      inject(name, factory) {
        if (name !== 'conversation.view') throw new Error('unexpected slot ' + name);
        return factory();
      },
      register(registration, Component) {
        registrations.push({ registration, Component });
        return () => {};
      }
    },
    effect(fn) {
      return fn();
    },
    remote: overrides.remote,
    sessions: overrides.sessions
  };

  const plugin = loaderConfig.factory(require);
  plugin.apply(ctx);

  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);

  return {
    registrations,
    container,
    root,
    state,
    listeners,
    dicts,
    remoteCalls,
    sessionCalls,
    setLocale(lang) {
      state.lang = lang;
      publish();
    }
  };
}

async function mount(harness, props, extras = {}) {
  const View = harness.registrations[0].Component;
  const baseProps = {
    sessionId: 'session-test',
    useProjection(key) {
      if (key === 'contextPressure') {
        return { pressureTokens: 45000, projectedTokens: 46000, contextWindow: 128000 };
      }
      if (key === 'contextBreakdown') {
        return { systemTokens: 5000, toolsTokens: 12000, messageTokens: 28000 };
      }
      return undefined;
    },
    ...extras
  };
  await act(async () => {
    harness.root.render(React.createElement(View, { ...baseProps, ...props }));
  });
  // Let the asynchronous command-catalog probe settle before assertions.
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
  return View;
}

function primaryButton(harness) {
  const button = harness.container.querySelector('[data-dsv-action="compact"]');
  if (!button) throw new Error('no primary compact button rendered');
  return button;
}

async function click(harness) {
  const button = primaryButton(harness);
  await act(async () => {
    button.dispatchEvent(new dom.window.MouseEvent('click', { bubbles: true }));
  });
  // Let the awaited promise chain inside the handler settle.
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
  return button;
}

const RELEASE = { ok: true, value: { result: { kind: 'success', text: 'Compacted 12 history items (~3456 tokens).', sourceEventSeq: 42 } } };

// Case 1: remote command channel, success path.
{
  const harness = makeHarness({
    remote: {
      commands: {
        async execute(sessionId, line, attachments) {
          harness.remoteCalls.push({ sessionId, line, attachments });
          return RELEASE;
        }
      }
    }
  });

  await mount(harness);
  const registration = harness.registrations[0].registration;
  check('slot name', registration.name === 'conversation.view', registration.name);
  check('cell id', registration.id === 'compaction', registration.id);
  check('order 25', registration.order === 25, String(registration.order));
  check('locale dicts registered', Boolean(harness.dicts.zh && harness.dicts.en));

  const text = harness.container.textContent;
  check('zh title rendered', text.includes('上下文压缩'), text);
  check('occupancy percent (35.2%)', text.includes('35.2%'), text);
  check('used tokens (45.0k)', text.includes('45.0k'), text);
  check('window (128.0k)', text.includes('128.0k'), text);
  check('composition total (45.0k)', text.includes('45.0k'), text);
  check('system share (5.0k · 11%)', text.includes('5.0k · 11%'), text);
  check('run label', text.includes('立即压缩'), text);
  check('catalog unknown notice', text.includes('未能读取会话命令列表'), text);
  check('recheck affordance', text.includes('重新检测'), text);
  check('primary enabled after unknown', !primaryButton(harness).disabled, 'disabled');

  await click(harness);
  check('one remote call', harness.remoteCalls.length === 1, String(harness.remoteCalls.length));
  check(
    'command line',
    harness.remoteCalls[0] && harness.remoteCalls[0].line === '/compact',
    harness.remoteCalls[0] && harness.remoteCalls[0].line
  );
  check(
    'session id passed',
    harness.remoteCalls[0] && harness.remoteCalls[0].sessionId === 'session-test',
    harness.remoteCalls[0] && harness.remoteCalls[0].sessionId
  );
  const after = harness.container.textContent;
  check('done label', after.includes('压缩完成'), after);
  check('host detail shown', after.includes('Compacted 12 history items (~3456 tokens).'), after);
  check('tab label zh', registration.label() === '压缩', registration.label());

  harness.setLocale('en');
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
  check('en title after switch', harness.container.textContent.includes('Context compaction'), harness.container.textContent);
  check('tab label en', registration.label() === 'Compaction', registration.label());
  await act(async () => harness.root.unmount());
}

// Case 2: remote reports an error.
{
  const harness = makeHarness({
    remote: {
      commands: {
        async execute() {
          return { ok: false, error: { code: 'forbidden', message: 'command.execute rejected' } };
        }
      }
    }
  });
  await mount(harness);
  await click(harness);
  const text = harness.container.textContent;
  check('error label', text.includes('压缩失败'), text);
  check('error detail', text.includes('command.execute rejected'), text);
  await act(async () => harness.root.unmount());
}

// Case 3: no remote channel -> session command fallback.
{
  const harness = makeHarness({
    sessions: {
      binding() {
        return {
          session: {
            async command(line) {
              harness.sessionCalls.push(line);
              return { ok: true, value: { matched: true } };
            }
          }
        };
      }
    }
  });
  await mount(harness);
  await click(harness);
  check('fallback called once', harness.sessionCalls.length === 1, String(harness.sessionCalls.length));
  check('fallback line', harness.sessionCalls[0] === '/compact', harness.sessionCalls[0]);
  check('fallback done label', harness.container.textContent.includes('压缩完成'), harness.container.textContent);
  await act(async () => harness.root.unmount());
}

// Case 4: unmatched command through the fallback.
{
  const harness = makeHarness({
    sessions: {
      binding() {
        return { session: { async command() { return { ok: true, value: { matched: false } }; } } };
      }
    }
  });
  await mount(harness);
  await click(harness);
  check('unmatched detail', harness.container.textContent.includes('压缩命令不可用或格式错误。'), harness.container.textContent);
  await act(async () => harness.root.unmount());
}

// Case 5: no session bound -> disabled button, no command attempt.
{
  const harness = makeHarness({
    remote: { commands: { async execute() { throw new Error('should not be called'); } } }
  });
  await mount(harness, { sessionId: undefined });
  const button = primaryButton(harness);
  check('button disabled without session', Boolean(button.disabled), String(button.disabled));
  await act(async () => harness.root.unmount());
}

// Case 6: empty projections -> placeholder copy, no crash.
{
  const harness = makeHarness({ remote: { commands: { async execute() { return RELEASE; } } } });
  await mount(harness, {}, {
    useProjection(key) {
      if (key === 'contextPressure') return undefined;
      return undefined;
    }
  });
  const text = harness.container.textContent;
  check('empty hint', text.includes('尚未记录任何请求'), text);
  check('placeholder percent', text.includes('—'), text);
  await act(async () => harness.root.unmount());
}

// Case 7: command catalog advertises /compact -> ready notice, button enabled.
{
  const harness = makeHarness({
    remote: {
      commands: {
        async list() {
          return { ok: true, value: [{ name: 'compact', description: 'Compact older conversation history' }] };
        },
        async execute() {
          return RELEASE;
        }
      }
    }
  });
  await mount(harness);
  const text = harness.container.textContent;
  check('catalog ready notice', text.includes('/compact 命令在本会话可用。'), text);
  check('primary enabled when ready', !primaryButton(harness).disabled, text);
  await act(async () => harness.root.unmount());
}

// Case 8: catalog proves /compact absent -> explains, disables, offers panel link.
{
  let opened = null;
  const harness = makeHarness({
    remote: {
      commands: {
        async list() {
          return { ok: true, value: [{ name: 'help' }] };
        },
        async execute() {
          throw new Error('the absent command must not be executed');
        }
      }
    }
  });
  await mount(
    harness,
    {},
    {
      openView(view) {
        opened = view;
      }
    }
  );
  const text = harness.container.textContent;
  check('catalog absent notice', text.includes('本 profile 未注册原生 /compact'), text);
  check('primary disabled when absent', primaryButton(harness).disabled, text);
  check('panel link offered', text.includes('打开上下文面板'), text);
  const panel = [...harness.container.querySelectorAll('button')].find(
    (button) => button.textContent === '打开上下文面板'
  );
  await act(async () => {
    panel.dispatchEvent(new dom.window.MouseEvent('click', { bubbles: true }));
  });
  check('panel view opened', opened === 'bili-context', String(opened));
  check('no command executed while absent', harness.remoteCalls.length === 0, String(harness.remoteCalls.length));
  await act(async () => harness.root.unmount());
}

// Case 9: catalog request fails -> unknown notice, button still enabled.
{
  const harness = makeHarness({
    remote: {
      commands: {
        async list() {
          return { ok: false, error: { code: 'no-session', message: 'session is not retained' } };
        },
        async execute() {
          return RELEASE;
        }
      }
    }
  });
  await mount(harness);
  const text = harness.container.textContent;
  check('catalog failure notice', text.includes('未能读取会话命令列表'), text);
  check('primary enabled after list failure', !primaryButton(harness).disabled, text);
  await act(async () => harness.root.unmount());
}

if (failures.length > 0) {
  console.error('\n' + failures.length + ' failure(s):');
  for (const failure of failures) console.error(' - ' + failure);
  process.exit(1);
}
console.log('\nall smoke checks passed');
