//! "Discard All Unstaged Changes": restores every tracked file to its staged
//! version and trashes every untracked file, in one confirmed operation.

use super::*;

impl GitPanel {
    /// Files with unstaged changes, the same set the "Unstaged" section shows.
    /// Conflicted files are left out: discarding them would drop the conflict
    /// markers without resolving the merge.
    fn unstaged_discard_entries<'a>(
        &'a self,
        repo: &'a Repository,
    ) -> impl Iterator<Item = &'a GitStatusEntry> + 'a {
        self.change_entries.iter().filter(move |entry| {
            !entry.status.is_conflicted()
                && !repo.had_conflict_on_last_merge_head_change(&entry.repo_path)
                && Self::stage_status_for_entry(entry, repo).has_unstaged()
        })
    }

    pub(super) fn has_discardable_unstaged_changes(&self, cx: &App) -> bool {
        self.active_repository.as_ref().is_some_and(|repo| {
            self.unstaged_discard_entries(repo.read(cx))
                .next()
                .is_some()
        })
    }

    /// Discards the unstaged half of every change. A tracked file goes back to
    /// its index version, so staged changes stay. An untracked file goes to the
    /// trash. Ignored files never have a status entry, so they stay.
    pub(super) fn discard_all_unstaged_changes(
        &mut self,
        _: &DiscardAllUnstagedChanges,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(repo) = self.active_repository.clone() else {
            return;
        };
        let targets = self
            .unstaged_discard_entries(repo.read(cx))
            .map(|entry| DiscardTarget::new(entry.clone(), DiscardScope::Unstaged))
            .collect::<Vec<_>>();
        if targets.is_empty() {
            return;
        }

        let trashed_count = targets.iter().filter(|t| t.is_trashed()).count();
        let restored_count = targets.len() - trashed_count;
        let detail = discard_all_unstaged_detail(restored_count, trashed_count);
        let prompt = window.prompt(
            PromptLevel::Warning,
            "Discard all unstaged changes?",
            Some(&detail),
            &["Discard Unstaged Changes", "Cancel"],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if prompt.await.ok() != Some(0) {
                return;
            }
            this.update_in(cx, |this, window, cx| {
                this.revert_entries(targets, true, window, cx);
            })
            .ok();
        })
        .detach();
    }
}

fn discard_all_unstaged_detail(restored_count: usize, trashed_count: usize) -> String {
    let files = |count: usize| match count {
        1 => "1 file".to_string(),
        count => format!("{count} files"),
    };
    let mut lines = Vec::new();
    if restored_count > 0 {
        lines.push(format!(
            "Unstaged changes to {} will be lost. Each file goes back to its staged version.",
            files(restored_count)
        ));
    }
    if trashed_count > 0 {
        lines.push(format!(
            "{} not tracked by Git will move to the trash.",
            files(trashed_count)
        ));
    }
    lines.push("Staged changes and ignored files will not change.".to_string());
    lines.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::super::tests::{
        await_git_panel_entries, init_test, setup_git_panel_with_index_contents, worktree_and_index,
    };
    use super::*;
    use gpui::{TestAppContext, VisualTestContext};
    use project::FakeFs;
    use serde_json::json;
    use util::path;

    async fn is_file(fs: &FakeFs, path: &str) -> bool {
        fs.is_file(&Path::new(path!("/project")).join(path)).await
    }

    fn discard_all(panel: &Entity<GitPanel>, cx: &mut VisualTestContext) -> (String, String) {
        panel.update_in(cx, |panel, window, cx| {
            panel.discard_all_unstaged_changes(&DiscardAllUnstagedChanges, window, cx);
        });
        let (message, detail) = cx
            .pending_prompt()
            .expect("discarding all unstaged changes should ask for confirmation");
        (message, detail)
    }

    #[gpui::test]
    async fn test_discard_all_unstaged_changes(cx: &mut TestAppContext) {
        init_test(cx);
        let (fs, panel, mut cx) = setup_git_panel_with_index_contents(
            cx,
            &[
                (".gitignore", "*.log\n"),
                ("modified.txt", "head\n"),
                ("partial.txt", "head\n"),
                ("staged.txt", "head\n"),
                ("deleted.txt", "head\n"),
            ],
            &[
                (".gitignore", "*.log\n"),
                ("modified.txt", "head\n"),
                ("partial.txt", "staged\n"),
                ("staged.txt", "staged\n"),
                ("deleted.txt", "head\n"),
                ("added.txt", "added\n"),
                ("added_modified.txt", "added\n"),
            ],
            json!({
                ".git": {},
                ".gitignore": "*.log\n",
                "modified.txt": "unstaged\n",
                "partial.txt": "unstaged\n",
                "staged.txt": "staged\n",
                "added.txt": "added\n",
                "added_modified.txt": "unstaged\n",
                "untracked.txt": "untracked\n",
                "nested": { "untracked.txt": "untracked\n" },
                "ignored.log": "ignored\n",
            }),
        )
        .await;

        let (message, detail) = discard_all(&panel, &mut cx);
        assert_eq!(message, "Discard all unstaged changes?");
        // modified, partial, deleted and added_modified are restored. The two
        // untracked files are trashed.
        assert_eq!(
            detail,
            "Unstaged changes to 4 files will be lost. Each file goes back to its staged version.\
             \n\n2 files not tracked by Git will move to the trash.\
             \n\nStaged changes and ignored files will not change."
        );
        cx.simulate_prompt_answer("Discard Unstaged Changes");
        cx.run_until_parked();
        await_git_panel_entries(&panel, &mut cx).await;

        // Unstaged changes to tracked files are gone, staged changes stay.
        for (path, expected) in [
            ("modified.txt", "head\n"),
            ("partial.txt", "staged\n"),
            ("staged.txt", "staged\n"),
            ("deleted.txt", "head\n"),
            ("added.txt", "added\n"),
            ("added_modified.txt", "added\n"),
        ] {
            assert_eq!(
                worktree_and_index(&fs, path).await,
                (expected.to_string(), Some(expected.to_string())),
                "{path}"
            );
        }

        // Untracked files are trashed, ignored files stay.
        assert!(!is_file(&fs, "untracked.txt").await);
        assert!(!is_file(&fs, "nested/untracked.txt").await);
        assert!(is_file(&fs, "ignored.log").await);
        assert_eq!(
            fs.load(Path::new(path!("/project/ignored.log")))
                .await
                .unwrap(),
            "ignored\n"
        );

        panel.read_with(&cx, |panel, cx| {
            assert!(!panel.has_unstaged_changes());
            assert!(!panel.has_discardable_unstaged_changes(cx));
            assert!(panel.has_staged_changes());
        });
    }

    #[gpui::test]
    async fn test_discard_all_unstaged_changes_cancel(cx: &mut TestAppContext) {
        init_test(cx);
        let (fs, panel, mut cx) = setup_git_panel_with_index_contents(
            cx,
            &[("modified.txt", "head\n")],
            &[("modified.txt", "head\n")],
            json!({
                ".git": {},
                "modified.txt": "unstaged\n",
                "untracked.txt": "untracked\n",
            }),
        )
        .await;

        discard_all(&panel, &mut cx);
        cx.simulate_prompt_answer("Cancel");
        cx.run_until_parked();

        assert_eq!(
            worktree_and_index(&fs, "modified.txt").await,
            ("unstaged\n".into(), Some("head\n".into()))
        );
        assert!(is_file(&fs, "untracked.txt").await);
    }

    #[gpui::test]
    async fn test_discard_all_unstaged_changes_prompt_names_each_effect(cx: &mut TestAppContext) {
        init_test(cx);
        // Only untracked files: the prompt names only the trash effect.
        let (_fs, panel, mut cx) = setup_git_panel_with_index_contents(
            cx,
            &[],
            &[],
            json!({ ".git": {}, "untracked.txt": "untracked\n" }),
        )
        .await;
        let (_, detail) = discard_all(&panel, &mut cx);
        assert_eq!(
            detail,
            "1 file not tracked by Git will move to the trash.\
             \n\nStaged changes and ignored files will not change."
        );
        cx.simulate_prompt_answer("Cancel");
    }

    #[gpui::test]
    async fn test_discard_all_unstaged_changes_without_unstaged_changes(cx: &mut TestAppContext) {
        init_test(cx);
        let (fs, panel, mut cx) = setup_git_panel_with_index_contents(
            cx,
            &[(".gitignore", "*.log\n"), ("staged.txt", "head\n")],
            &[(".gitignore", "*.log\n"), ("staged.txt", "staged\n")],
            json!({
                ".git": {},
                ".gitignore": "*.log\n",
                "staged.txt": "staged\n",
                "ignored.log": "ignored\n",
            }),
        )
        .await;

        // Only staged changes and ignored files: nothing to discard, no prompt.
        panel.update_in(&mut cx, |panel, window, cx| {
            assert!(!panel.has_discardable_unstaged_changes(cx));
            panel.discard_all_unstaged_changes(&DiscardAllUnstagedChanges, window, cx);
        });
        assert!(!cx.has_pending_prompt());
        assert!(is_file(&fs, "ignored.log").await);
        assert_eq!(
            worktree_and_index(&fs, "staged.txt").await,
            ("staged\n".into(), Some("staged\n".into()))
        );
    }
}
