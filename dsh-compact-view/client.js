/**
 * Client half of dsh-compact-view.
 *
 * Registers one Conversation View cell (`conversation.view`) that shows the
 * session's live context occupancy from the official token-meter projections and
 * runs the built-in `/compact` command on demand.
 *
 * The compaction entry point is adaptive: the view probes the session command
 * catalog first, because some profiles delegate context compaction to an
 * external engine and never mount `@deepseek-ai/dsh-command-compact`. When the
 * catalog proves `/compact` absent the button is disabled and the view explains
 * why instead of failing on click.
 */
window.__ModuleLoader__.load({
  id: 'dsh-compact-view',
  factory(require) {
    const React = require('react');
    const h = React.createElement;

    const NS = 'dsh-compact-view';
    const VIEW_ID = 'compaction';
    const VIEW_ORDER = 25;
    const COMMAND_LINE = '/compact';
    // View id used by the billion-context engine for its own context panel. It is
    // only offered as a fallback link; the click is a no-op when the view is absent.
    const PANEL_VIEW_ID = 'bili-context';

    const STRINGS = {
      en: {
        tab: 'Compaction',
        title: 'Context compaction',
        subtitle: 'Live context occupancy for this session, with one-click compaction of older history.',
        occupancy: 'Occupancy',
        used: 'Used',
        windowLabel: 'Window',
        empty: 'No request recorded yet. Send a message and this gauge fills in.',
        composition: 'Composition (next request)',
        system: 'System prompt',
        tools: 'Tool schemas',
        messages: 'Messages',
        actionTitle: 'Compact now',
        actionHint: 'Runs /compact in this session. Older history is replaced by a summary; recent turns stay in place.',
        run: 'Compact now',
        running: 'Compacting…',
        done: 'Compaction finished',
        failed: 'Compaction failed',
        unavailable: 'This client cannot reach the command channel.',
        unbound: 'This view is not bound to a session.',
        unknownCommand: 'The compact command is unavailable or malformed.',
        commandReady: '/compact is available in this session.',
        commandAbsent:
          'This profile does not register native /compact: context compaction is delegated to an external engine (for example billion-context ACP), which compacts on its own policy.',
        commandUnknown:
          'Could not read the session command catalog. The button still tries /compact.',
        recheck: 'Recheck',
        openPanel: 'Open context panel',
        tokens: 'tokens'
      },
      zh: {
        tab: '压缩',
        title: '上下文压缩',
        subtitle: '查看本会话的实时上下文占用，并一键压缩较早的历史上下文。',
        occupancy: '上下文占用',
        used: '已用',
        windowLabel: '窗口',
        empty: '尚未记录任何请求。发送一条消息后即可看到占用情况。',
        composition: '构成（下一次请求）',
        system: '系统提示词',
        tools: '工具定义',
        messages: '消息',
        actionTitle: '立即压缩',
        actionHint: '在本会话执行 /compact：较早的历史会被摘要替换，最近的对话保持不变。',
        run: '立即压缩',
        running: '正在压缩…',
        done: '压缩完成',
        failed: '压缩失败',
        unavailable: '当前客户端无法访问命令通道。',
        unbound: '当前视图未绑定会话。',
        unknownCommand: '压缩命令不可用或格式错误。',
        commandReady: '/compact 命令在本会话可用。',
        commandAbsent:
          '本 profile 未注册原生 /compact：上下文压缩由外部引擎（例如 billion-context ACP）按自身策略自动接管。',
        commandUnknown: '未能读取会话命令列表；按钮仍会尝试执行 /compact。',
        recheck: '重新检测',
        openPanel: '打开上下文面板',
        tokens: 'tokens'
      }
    };

    const styles = {
      page: {
        height: '100%',
        overflowY: 'auto',
        background: 'var(--dsw-alias-bg-base)',
        color: 'var(--dsw-alias-label-primary)',
        padding: '24px 20px 40px'
      },
      stack: {
        maxWidth: 760,
        margin: '0 auto',
        display: 'flex',
        flexDirection: 'column',
        gap: 16
      },
      header: { display: 'flex', flexDirection: 'column', gap: 4 },
      title: { margin: 0, fontSize: 18, fontWeight: 600 },
      subtitle: {
        margin: 0,
        fontSize: 13,
        lineHeight: 1.55,
        color: 'var(--dsw-alias-label-secondary)'
      },
      card: {
        display: 'flex',
        flexDirection: 'column',
        gap: 12,
        padding: 16,
        borderRadius: 12,
        border: '1px solid var(--dsw-alias-border-l1)',
        background: 'var(--dsw-alias-bg-layer-1)'
      },
      cardHead: {
        display: 'flex',
        alignItems: 'baseline',
        justifyContent: 'space-between',
        gap: 12
      },
      cardTitle: { margin: 0, fontSize: 14, fontWeight: 600 },
      percent: {
        fontSize: 28,
        fontWeight: 600,
        lineHeight: 1,
        fontVariantNumeric: 'tabular-nums'
      },
      track: {
        display: 'flex',
        height: 8,
        borderRadius: 999,
        overflow: 'hidden',
        background: 'var(--dsw-alias-bg-layer-2)'
      },
      fill: {
        height: '100%',
        borderRadius: 999,
        transition: 'width 200ms ease, background-color 200ms ease'
      },
      metaRow: {
        display: 'flex',
        justifyContent: 'space-between',
        gap: 12,
        fontSize: 12,
        color: 'var(--dsw-alias-label-secondary)'
      },
      hint: {
        margin: 0,
        fontSize: 12,
        lineHeight: 1.55,
        color: 'var(--dsw-alias-label-secondary)'
      },
      legend: { display: 'flex', flexDirection: 'column', gap: 6 },
      legendRow: { display: 'flex', alignItems: 'center', gap: 8, fontSize: 12 },
      swatch: { flex: '0 0 auto', width: 8, height: 8, borderRadius: 2 },
      legendLabel: { flex: '1 1 auto', color: 'var(--dsw-alias-label-secondary)' },
      legendValue: { fontVariantNumeric: 'tabular-nums' },
      actionRow: { display: 'flex', alignItems: 'center', gap: 12 },
      button: {
        appearance: 'none',
        border: 'none',
        borderRadius: 8,
        padding: '8px 14px',
        fontSize: 13,
        fontWeight: 600,
        cursor: 'pointer',
        background: 'var(--dsw-alias-brand-primary)',
        color: '#fff'
      },
      buttonDisabled: { opacity: 0.55, cursor: 'default' },
      statusBox: {
        display: 'flex',
        flexDirection: 'column',
        gap: 4,
        paddingTop: 10,
        borderTop: '1px solid var(--dsw-alias-border-l1)'
      },
      statusLabel: { fontSize: 12, fontWeight: 600 },
      statusDetail: {
        margin: 0,
        fontSize: 12,
        lineHeight: 1.55,
        whiteSpace: 'pre-wrap',
        color: 'var(--dsw-alias-label-secondary)',
        fontFamily: 'ui-monospace, SFMono-Regular, Menlo, Consolas, monospace'
      },
      notice: {
        display: 'flex',
        flexDirection: 'column',
        gap: 8,
        padding: '10px 12px',
        borderRadius: 8,
        border: '1px solid var(--dsw-alias-border-l1)',
        background: 'var(--dsw-alias-bg-layer-2)'
      },
      noticeRow: { display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' },
      dot: { flex: '0 0 auto', width: 6, height: 6, borderRadius: '50%' },
      noticeText: {
        margin: 0,
        fontSize: 12,
        lineHeight: 1.55,
        color: 'var(--dsw-alias-label-secondary)'
      },
      ghostButton: {
        appearance: 'none',
        borderRadius: 8,
        padding: '4px 10px',
        fontSize: 12,
        fontWeight: 600,
        cursor: 'pointer',
        border: '1px solid var(--dsw-alias-border-l1)',
        background: 'transparent',
        color: 'var(--dsw-alias-label-primary)'
      }
    };

    function readNumber(source, key) {
      if (!source || typeof source !== 'object') return null;
      const value = source[key];
      return typeof value === 'number' && Number.isFinite(value) ? value : null;
    }

    function formatTokens(value) {
      if (typeof value !== 'number' || !Number.isFinite(value)) return '—';
      if (value >= 1e6) return (value / 1e6).toFixed(1) + 'M';
      if (value >= 1e3) return (value / 1e3).toFixed(1) + 'k';
      return String(Math.round(value));
    }

    function useTranslate(ctx) {
      const locale = ctx.locale;
      const subscribe = React.useCallback((onChange) => locale.subscribe(onChange), [locale]);
      const getSnapshot = React.useCallback(() => locale.getSnapshot(), [locale]);
      React.useSyncExternalStore(subscribe, getSnapshot);
      return React.useMemo(() => locale.bind(NS), [locale]);
    }

    function StatusLine({ state, t }) {
      if (state.status === 'idle') return null;
      if (state.status === 'running') {
        return h('p', { style: styles.hint }, t('running'));
      }
      const ok = state.status === 'ok';
      return h(
        'div',
        { style: styles.statusBox },
        h(
          'span',
          {
            style: {
              ...styles.statusLabel,
              color: ok
                ? 'var(--dsw-alias-state-success-primary)'
                : 'var(--dsw-alias-state-error-primary)'
            }
          },
          ok ? t('done') : t('failed')
        ),
        state.detail ? h('p', { style: styles.statusDetail }, state.detail) : null
      );
    }

    function CommandState({ catalog, t, onRecheck, onOpenPanel }) {
      if (catalog.status === 'checking') return null;
      const ready = catalog.status === 'ready';
      const color = ready
        ? 'var(--dsw-alias-state-success-primary)'
        : catalog.status === 'absent'
          ? 'var(--dsw-alias-state-warn-primary)'
          : 'var(--dsw-alias-state-idle-primary)';
      const text = ready
        ? t('commandReady')
        : catalog.status === 'absent'
          ? t('commandAbsent')
          : t('commandUnknown');
      return h(
        'div',
        { style: styles.notice },
        h(
          'div',
          { style: styles.noticeRow },
          h('span', { style: { ...styles.dot, background: color } }),
          h('span', { style: styles.noticeText }, text)
        ),
        h(
          'div',
          { style: styles.noticeRow },
          h('button', { type: 'button', style: styles.ghostButton, onClick: onRecheck }, t('recheck')),
          catalog.status === 'absent' && onOpenPanel
            ? h('button', { type: 'button', style: styles.ghostButton, onClick: onOpenPanel }, t('openPanel'))
            : null
        )
      );
    }

    function makeView(ctx) {
      return function CompactView(props) {
        const t = useTranslate(ctx);
        const sessionId = props.sessionId;
        const useProjection = props.useProjection;
        const pressure = useProjection ? useProjection('contextPressure') : undefined;
        const breakdown = useProjection ? useProjection('contextBreakdown') : undefined;
        const [state, setState] = React.useState({ status: 'idle', detail: '' });
        const [catalog, setCatalog] = React.useState({ status: 'checking', hasCompact: false });

        const probeCommands = React.useCallback(async () => {
          setCatalog({ status: 'checking', hasCompact: false });
          const remoteCommands = ctx.remote && ctx.remote.commands;
          if (!sessionId || !remoteCommands || typeof remoteCommands.list !== 'function') {
            setCatalog({ status: 'unknown', hasCompact: false });
            return;
          }
          let descriptors = null;
          try {
            const result = await remoteCommands.list(sessionId);
            if (result && result.ok && Array.isArray(result.value)) descriptors = result.value;
          } catch (error) {
            descriptors = null;
          }
          if (descriptors === null) {
            setCatalog({ status: 'unknown', hasCompact: false });
            return;
          }
          const hasCompact = descriptors.some(
            (descriptor) =>
              descriptor &&
              typeof descriptor.name === 'string' &&
              descriptor.name.replace(/^\//, '') === 'compact'
          );
          setCatalog({ status: hasCompact ? 'ready' : 'absent', hasCompact });
        }, [sessionId]);

        React.useEffect(() => {
          void probeCommands();
        }, [probeCommands]);

        const openPanel = React.useMemo(() => {
          const openView = props.openView;
          if (typeof openView !== 'function') return undefined;
          return () => {
            try {
              openView(PANEL_VIEW_ID, '');
            } catch (error) {
              // The panel view only exists while an external engine registers it.
            }
          };
        }, [props.openView]);

        const pressureTokens = readNumber(pressure, 'pressureTokens');
        const contextWindow = readNumber(pressure, 'contextWindow');
        const pct =
          pressureTokens !== null && contextWindow && contextWindow > 0
            ? (pressureTokens / contextWindow) * 100
            : null;

        const systemTokens = readNumber(breakdown, 'systemTokens') || 0;
        const toolsTokens = readNumber(breakdown, 'toolsTokens') || 0;
        const messageTokens = readNumber(breakdown, 'messageTokens') || 0;
        const compositionTotal = systemTokens + toolsTokens + messageTokens;

        const segments = [
          {
            key: 'system',
            label: t('system'),
            value: systemTokens,
            color: 'var(--dsw-alias-brand-primary)'
          },
          {
            key: 'tools',
            label: t('tools'),
            value: toolsTokens,
            color: 'var(--dsw-alias-state-success-primary)'
          },
          {
            key: 'messages',
            label: t('messages'),
            value: messageTokens,
            color: 'var(--dsw-alias-state-warn-primary)'
          }
        ];

        const barColor =
          pct === null
            ? 'var(--dsw-alias-state-idle-primary)'
            : pct >= 85
              ? 'var(--dsw-alias-state-error-primary)'
              : pct >= 60
                ? 'var(--dsw-alias-state-warn-primary)'
                : 'var(--dsw-alias-brand-primary)';

        const runCompact = React.useCallback(async () => {
          if (!sessionId) {
            setState({ status: 'error', detail: t('unbound') });
            return;
          }
          setState({ status: 'running', detail: '' });
          try {
            const remote = ctx.remote;
            if (remote && remote.commands && typeof remote.commands.execute === 'function') {
              const result = await remote.commands.execute(sessionId, COMMAND_LINE, []);
              if (!result.ok) {
                setState({
                  status: 'error',
                  detail: String(
                    (result.error && result.error.message) ||
                      (result.error && result.error.code) ||
                      'error'
                  )
                });
                return;
              }
              if (result.value === undefined) {
                setState({ status: 'error', detail: t('unknownCommand') });
                return;
              }
              const executed = result.value.result;
              if (executed && executed.kind === 'error') {
                setState({ status: 'error', detail: executed.text || t('failed') });
                return;
              }
              setState({ status: 'ok', detail: (executed && executed.text) || '' });
              return;
            }

            const binding =
              ctx.sessions && typeof ctx.sessions.binding === 'function'
                ? ctx.sessions.binding(sessionId)
                : undefined;
            if (binding && binding.session && typeof binding.session.command === 'function') {
              const result = await binding.session.command(COMMAND_LINE);
              if (!result.ok) {
                setState({
                  status: 'error',
                  detail: String((result.error && result.error.message) || 'error')
                });
                return;
              }
              if (!result.value || !result.value.matched) {
                setState({ status: 'error', detail: t('unknownCommand') });
                return;
              }
              setState({ status: 'ok', detail: '' });
              return;
            }

            setState({ status: 'error', detail: t('unavailable') });
          } catch (error) {
            setState({
              status: 'error',
              detail: String((error && error.message) || error)
            });
          }
        }, [sessionId, t]);

        const disabled = !sessionId || state.status === 'running' || catalog.status === 'absent';

        return h(
          'div',
          { style: styles.page },
          h(
            'div',
            { style: styles.stack },
            h(
              'header',
              { style: styles.header },
              h('h2', { style: styles.title }, t('title')),
              h('p', { style: styles.subtitle }, t('subtitle'))
            ),

            h(
              'section',
              { style: styles.card },
              h(
                'div',
                { style: styles.cardHead },
                h('h3', { style: styles.cardTitle }, t('occupancy')),
                h(
                  'span',
                  { style: { ...styles.percent, color: barColor } },
                  pct === null ? '—' : pct.toFixed(1) + '%'
                )
              ),
              h(
                'div',
                { style: styles.track },
                h('div', {
                  style: {
                    ...styles.fill,
                    width: (pct === null ? 0 : Math.min(100, pct)) + '%',
                    background: barColor
                  }
                })
              ),
              h(
                'div',
                { style: styles.metaRow },
                h(
                  'span',
                  null,
                  t('used') +
                    ' ' +
                    formatTokens(pressureTokens) +
                    ' ' +
                    t('tokens')
                ),
                h(
                  'span',
                  null,
                  t('windowLabel') +
                    ' ' +
                    (contextWindow ? formatTokens(contextWindow) + ' ' + t('tokens') : '—')
                )
              ),
              pct === null ? h('p', { style: styles.hint }, t('empty')) : null
            ),

            h(
              'section',
              { style: styles.card },
              h(
                'div',
                { style: styles.cardHead },
                h('h3', { style: styles.cardTitle }, t('composition'))
              ),
              compositionTotal > 0
                ? h(
                    'div',
                    { style: styles.track },
                    segments.map((segment) =>
                      h('div', {
                        key: segment.key,
                        style: {
                          width: (segment.value / compositionTotal) * 100 + '%',
                          height: '100%',
                          background: segment.color
                        }
                      })
                    )
                  )
                : h('p', { style: styles.hint }, t('empty')),
              h(
                'div',
                { style: styles.legend },
                segments.map((segment) =>
                  h(
                    'div',
                    { key: segment.key, style: styles.legendRow },
                    h('span', { style: { ...styles.swatch, background: segment.color } }),
                    h('span', { style: styles.legendLabel }, segment.label),
                    h(
                      'span',
                      { style: styles.legendValue },
                      formatTokens(segment.value) +
                        ' · ' +
                        (compositionTotal > 0
                          ? Math.round((segment.value / compositionTotal) * 100) + '%'
                          : '—')
                    )
                  )
                )
              )
            ),

            h(
              'section',
              { style: styles.card },
              h(
                'div',
                { style: styles.cardHead },
                h('h3', { style: styles.cardTitle }, t('actionTitle'))
              ),
              h('p', { style: styles.hint }, t('actionHint')),
              h(CommandState, {
                catalog,
                t,
                onRecheck: () => {
                  void probeCommands();
                },
                onOpenPanel: openPanel
              }),
              h(
                'div',
                { style: styles.actionRow },
                h(
                  'button',
                  {
                    type: 'button',
                    'data-dsv-action': 'compact',
                    disabled,
                    onClick: () => {
                      void runCompact();
                    },
                    style: disabled
                      ? { ...styles.button, ...styles.buttonDisabled }
                      : styles.button
                  },
                  state.status === 'running' ? t('running') : t('run')
                )
              ),
              h(StatusLine, { state, t })
            )
          )
        );
      };
    }

    return {
      inject: ['slots', 'locale', 'remote', 'sessions'],
      apply(ctx) {
        const t = ctx.locale.bind(NS);

        ctx.effect(() => {
          const disposeEn = ctx.locale.register(NS, 'en', STRINGS.en);
          const disposeZh = ctx.locale.register(NS, 'zh', STRINGS.zh);
          return () => {
            disposeEn();
            disposeZh();
          };
        });

        const View = makeView(ctx);

        ctx.slots.inject('conversation.view', () =>
          ctx.slots.register(
            {
              name: 'conversation.view',
              id: VIEW_ID,
              order: VIEW_ORDER,
              label: () => t('tab')
            },
            View
          )
        );
      }
    };
  }
});
