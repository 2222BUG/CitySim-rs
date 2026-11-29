/**
 * Host half of dsh-compact-view.
 *
 * The Session View itself is rendered by the Client half (`./client`). Compaction
 * is executed through the built-in `/compact` command provided by
 * `@deepseek-ai/dsh-command-compact`, which routes to whichever compaction
 * provider the profile runs. The Host half therefore owns no runtime behavior;
 * it exists so the bundle has a patch row and can carry localized metadata.
 */
export function apply() {}
