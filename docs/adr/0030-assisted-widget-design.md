# Assisted designs in Widget Builder

## Context

[Pickit](https://github.com/dengo07/pickit) gives Linux users a loop from
description to preview to refinement. It asks permission for generated data
commands. [Perch](https://perchondesk.com/) demonstrates handing a description
and widget format to an assistant of the user's choice.

## Decision

Keep the existing native design format and data sources. On request, construct
a short description of the selected widget's available parts, current arrangement
and the user's instructions. Omit account data, notes, readings, paths and the
current design's name and caption. An assistant can return a small JSON object
with ordered parts, labels and presentation choices. Reject unknown fields,
oversized results, invalid combinations and stale replies. Halcyon retains
control of the widget type, identity, version and checks. No generated scripts,
markup, provider definitions or file access.

Offer a manual copy/paste path for any assistant, including
[OpenCode](https://opencode.ai/docs/cli/). OpenCode normally delegates tool
execution and permissions to its shared background service. Keep the user in
control of that session. Where available, explicitly initiated one-shot runs use [Codex](https://learn.chatgpt.com/docs/non-interactive-mode)
or [Claude Code](https://code.claude.com/docs/en/cli-reference). Use fixed
arguments, non-interactive input over stdin, a temporary working directory,
tool restrictions and a time limit. Explain the assistant may use a paid,
online account. Do not install tools, request secrets, send silent prompts
or log requests and replies. Direct mode skips custom settings to avoid
project hooks and integrations. Use copy and paste for a custom provider.

## Consequences

A proposal is an undoable edit in the existing preview. The user decides
whether to save or apply it. The builder can refine a previous layout without
exposing live data. New native content still needs a reviewed Halcyon provider.

## Alternatives

Executing generated widgets would require a sandbox, an update mechanism
and a permissions interface. A hosted model requires accounts and another
data retention policy. Both add risk for a local desktop feature.
