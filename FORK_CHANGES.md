# What this fork changes

Changes on top of upstream Zed. See [FORK.md](FORK.md) for the workflow. Every PR into `custom` updates this list.

## Agent panel

- **Sticky user messages.** The current user message stays pinned at the top while you scroll a thread. Opaque background, text sized to `agent_buffer_font_size`. Turn on with `"agent": { "sticky_user_messages": true }`. Based on [ronharel02's closed upstream PR #57517](https://github.com/zed-industries/zed/pull/57517).
- **Live output for background Bash commands.** When Claude Code runs a Bash command in the background, its terminal card shows the output as it runs and finishes when the command exits. Needs acp-beta.
- **Subagent cards.** The acp-beta feature flag is always on, so Claude subagents show as cards. Release builds ignore the `feature_flags` setting, so this is a code change.

## Git panel

- **Discard All Unstaged Changes.** One action in the Git panel's changes menu (`git::DiscardAllUnstagedChanges`). It restores each tracked file to its staged version and moves untracked files to the trash, after one confirmation. Staged changes, ignored files and files with merge conflicts do not change.
