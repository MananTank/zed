# MananTank/zed fork

A personal build of [Zed](https://github.com/zed-industries/zed) with my own changes on top of stable releases.

## Branches and remotes

| Name | What it is |
| --- | --- |
| `custom` | Default branch. The build I run: an upstream stable tag plus my changes. |
| `main` | Exact mirror of `upstream/main`. Never commit to it. |
| `origin` | This fork, `MananTank/zed`. |
| `upstream` | `zed-industries/zed`. |

`custom` is currently based on **v1.31.0**.

## Changes in this fork

Keep this list current. Every PR into `custom` updates it.

- **Sticky user messages.** The agent panel keeps the current user message pinned at the top while you scroll a thread. Squash of [ronharel02/zed:agent-sticky-user-message](https://github.com/zed-industries/zed/pull/57517) (closed upstream; demand tracked in discussion #54490). Turn on with `"agent": { "sticky_user_messages": true }`.
- **Sticky header polish.** Opaque header background (`panel_overlay_background`, because themes with a transparent editor background showed text through it) and text sized to `agent_buffer_font_size`.
- **Background Bash output.** When Claude Code runs a Bash command in the background, its terminal card streams the output file and finishes on `[exited with code N]` or `[killed]`. Code is in `crates/acp_thread/src/acp_thread.rs`. ACP v2 path only, so it needs acp-beta.
- **acp-beta always on.** `AcpBetaFeatureFlag::enabled_for_all()` returns `true` in `crates/feature_flags/src/flags.rs`, so Claude subagents show as cards. The `feature_flags` setting does not work in release builds, so this has to be a code change.

## Make a change

1. `git switch custom && git pull`
2. `git switch -c <feature-name>`
3. Commit, push, and open a PR into `custom`. `gh repo set-default` points at this fork, so `gh pr create` targets it.
4. Squash-merge, so each feature is one commit on `custom`.
5. Update the list above in the same PR.

## Update to a new Zed release

Merge the release tag into `custom`. Do not rebase: with many changes, a rebase makes you fix the same conflicts once per commit, and it needs a force-push.

```sh
git switch custom
git fetch upstream --tags
git merge v1.32.0          # the new stable tag
# fix conflicts, then: git commit
git push
```

Then rebuild and install (below), and update the "based on" version at the top of this file.

- Merge each stable release soon after it ships. Skipping versions makes conflicts bigger.
- `git config rerere.enabled true` is set, so git reuses conflict fixes it has seen before.
- To see everything this fork changes: `git diff v1.32.0 custom` (use the current base tag).
- Keep `main` in sync with GitHub's "Sync fork" button or `git push origin upstream/main:main`.

## Send a change upstream

Make a branch from `upstream/main`, not from `custom`, and cherry-pick the feature's squashed commit:

```sh
git fetch upstream
git switch -c <feature-name>-upstream upstream/main
git cherry-pick <commit>
git push -u origin HEAD
gh pr create --repo zed-industries/zed
```

## Keep merges easy

- Put new code in new files or new crates. Keep edits to upstream files small: a call, a hook, a setting check.
- Put features behind a setting when you can, like `sticky_user_messages`.
- Do not reformat or move upstream code you do not need to change.

## Build and install

Release build, installed to `/Applications/Zed.app`:

```sh
script/bundle-mac -i
```

- The script ends with `exit 1` from the DMG step after the install succeeds. That is harmless.
- It needs Xcode's Metal toolchain: `xcodebuild -downloadComponent MetalToolchain`.
- The official app is backed up at `~/Applications/Zed-1.31.0-official.app`.
- Zed's auto-update replaces this build with the official one when a new stable release ships. Set `"auto_update": false` to stop that, or rebuild after you merge the release.

Dev build for quick UI checks (about 15 s to 2 min incremental):

```sh
cargo build -p zed
ZED_RELEASE_CHANNEL=dev ZED_DEVELOPMENT_USE_KEYCHAIN=1 target/debug/zed
```

The tag is the stable channel, so without `ZED_RELEASE_CHANNEL=dev` the dev binary sees the installed Zed and quits. The keychain variable shares Zed login and API keys. Thread history stays separate.

## Set up on a new machine

```sh
gh repo clone MananTank/zed && cd zed   # adds upstream automatically
gh repo set-default MananTank/zed
git config rerere.enabled true
git fetch upstream --tags
```
