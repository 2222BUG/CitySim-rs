# Compaction view

A Conversation View cell (next to Chat, Trajectory and Context) for watching and shrinking this
session's context.

## What it shows

- **Occupancy** — the live `contextPressure` projection: provider prompt size over the routed
  model's context window, with a severity-colored bar (brand < 60% ≤ warn < 85% ≤ error).
- **Composition** — the `contextBreakdown` projection split into system prompt, tool schemas and
  messages, with a stacked bar and per-part token counts.
- **Compact now** — runs the built-in `/compact` command for this session through the Host command
  channel, then reports the Host's own result text (items shadowed and tokens saved).

Both figures come from the token-meter projections the chat composer's context ring uses, so they
always agree with it.

## Adaptive compaction entry point

On mount the view asks the Host for this session's command catalog:

| catalog | behavior |
| --- | --- |
| contains `compact` | green dot, *"/compact is available in this session."*, button enabled |
| no `compact` | amber dot, explains that this profile delegates compaction to an external engine (for example billion-context ACP), button disabled, offers *Open context panel* when the owner exposes `openView` |
| catalog unreadable | grey dot, says the catalog could not be read, button still tries `/compact` |

This matters for profiles where an ACP/compaction plugin hooks the Host config and disables the
`@deepseek-ai/dsh-command-compact` row, so that native `/compact` never mounts. The view then never
pretends to compact: it says which engine owns compaction and points at that engine's own panel.

## Notes

- Compaction replaces older history with a summary; recent turns stay in place. The summary card is
  rendered in Chat as usual.
- The view is read-only apart from the compact action; no configuration is required.
- If a turn is running, the Host refuses manual compaction with a `busy` failure, which the view
  reports verbatim.
- *Recheck* re-probes the catalog without reloading the page (for example after a bundle change).

## 中文

会话视图：显示本会话的实时上下文占用（`contextPressure`）与构成（`contextBreakdown`），并提供
“立即压缩”按钮，通过宿主命令通道执行内置 `/compact`。视图挂载时会先读取会话命令列表：

- 列表含 `compact`：提示“/compact 命令在本会话可用”，按钮可点；
- 列表不含 `compact`：提示本 profile 把压缩交给外部引擎（如 billion-context ACP），按钮禁用，
  并在宿主提供 `openView` 时给出“打开上下文面板”入口；
- 列表读取失败：提示无法确认，按钮仍会尝试执行 `/compact`。

这样在 ACP 类插件禁用原生 `command-compact` 行、`/compact` 未注册的 profile 里，按钮不会假装
压缩成功。压缩摘要仍由聊天流正常展示；回合运行中时宿主会以 busy 拒绝，视图会原样显示失败原因。
