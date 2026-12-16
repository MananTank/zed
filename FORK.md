# MananTank/zed fork

A personal build of [Zed](https://github.com/zed-industries/zed) with my own changes on top of stable releases.

## Branches and remotes

| Name | What it is |
| --- | --- |
| `custom` | Default branch. The build I run: an upstream stable tag plus my changes. |
| `main` | Exact mirror of `upstream/main`. Never commit to it. |
| `origin` | This fork, `MananTank/zed`. |
| `upstream` | `zed-industries/zed`. |

`custom` is currently based on **v1.33.0**.

## Changes in this fork

See [FORK_CHANGES.md](FORK_CHANGES.md). To see the commits: `git log --oneline v1.33.0..custom` (use the current base tag).

## Make a change

1. `git switch custom && git pull`
2. `git switch -c <feature-name>`
3. Commit, push, and open a PR into `custom`. `gh repo set-default` points at this fork, so `gh pr create` targets it.
4. Squash-merge, so each feature is one commit on `custom`.
5. Update [FORK_CHANGES.md](FORK_CHANGES.md) in the same PR.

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
- This clone is shallow. If `git merge` reports "refusing to merge unrelated histories", run `git fetch upstream --deepen=300` and merge again. That fetches the older commits that connect the two releases.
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
MACOS_SIGNING_KEY=ZedLocal script/bundle-mac -i
```

- `MACOS_SIGNING_KEY` signs the app with the `ZedLocal` certificate (see "Signing certificate" below). Without it, the app gets an ad-hoc signature that changes on every build. macOS then treats each build as a new app and asks for the keychain password on launch.
- The script ends with `exit 1` from the DMG step after the install succeeds. That is harmless.
- It needs Xcode's Metal toolchain: `xcodebuild -downloadComponent MetalToolchain`.
- The official app is backed up at `~/Applications/Zed-1.31.0-official.app`.
- Zed's auto-update replaces this build with the official one when a new stable release ships. Set `"auto_update": false` to stop that, or rebuild after you merge the release.

Dev build for quick UI checks (about 15 s to 2 min incremental):

```sh
cargo build -p zed
ZED_RELEASE_CHANNEL=dev target/debug/zed
```

- The tag is the stable channel, so without `ZED_RELEASE_CHANNEL=dev` the dev binary sees the installed Zed and quits.
- The dev build keeps its Zed login and API keys in `~/.config/zed/development_credentials`, a plain-text file, not in the keychain. Sign in and add API keys once in the dev build. Thread history is also separate.
- Do not set `ZED_DEVELOPMENT_USE_KEYCHAIN=1`. It shares the keychain login, but every rebuild changes the binary's signature, so macOS asks for the keychain password on each launch.

### Signing certificate

A one-time setup, so that macOS remembers "Always Allow" for the keychain across rebuilds.

1. Open Keychain Access and select **Keychain Access → Certificate Assistant → Create a Certificate…**
2. Set **Name** to `ZedLocal` (no spaces: `script/bundle-mac` does not quote it), **Identity Type** to **Self Signed Root** and **Certificate Type** to **Code Signing**. Select **Let me override defaults** and set **Validity Period** to `3650` days. The default is 365 days, and `codesign` refuses an expired certificate. Keep the defaults on the other screens. Click **Create**.
3. Check it: `security find-identity -p codesigning` lists `ZedLocal`.
4. Build and install with `MACOS_SIGNING_KEY=ZedLocal script/bundle-mac -i`. On the first launch, enter the password and click **Always Allow**.

If `codesign` reports that the certificate is not trusted, open the certificate in Keychain Access and set **Trust → Code Signing** to **Always Trust**.

## Set up on a new machine

```sh
gh repo clone MananTank/zed && cd zed   # adds upstream automatically
gh repo set-default MananTank/zed
git config rerere.enabled true
git fetch upstream --tags
```
