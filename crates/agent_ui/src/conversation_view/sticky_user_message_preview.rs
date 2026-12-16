use std::ops::Range;

use editor::{Editor, EditorElement, EditorMode, EditorStyle, HighlightKey};
use gpui::{AnyElement, App, Entity, EntityId, TextStyle, WeakEntity, Window, relative};
use language::Buffer;
use multi_buffer::{MultiBuffer, MultiBufferOffset};
use settings::Settings as _;
use theme_settings::ThemeSettings;
use ui::prelude::*;
use workspace::Workspace;

use crate::{
    mention_set::{LoadingContext, insert_crease_for_mention},
    message_editor::MessageEditor,
    user_message_content::UserMessageContent,
};

/// Search matches in the sticky message, as byte ranges into the message's canonical text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StickyUserMessageSearchHighlights {
    pub(crate) ranges: Vec<(Range<usize>, bool)>,
}

/// Collects `(range, is_active)` matches. Returns `None` when there are none.
pub(crate) fn sticky_user_message_search_highlights(
    matches: impl IntoIterator<Item = (Range<usize>, bool)>,
) -> Option<StickyUserMessageSearchHighlights> {
    let ranges = matches
        .into_iter()
        .filter(|(range, _)| !range.is_empty())
        .collect::<Vec<_>>();
    (!ranges.is_empty()).then_some(StickyUserMessageSearchHighlights { ranges })
}

/// A read-only editor that shows a past user message in the sticky header.
///
/// It shares the text buffer of the message's own editor, so the text, the wrapping and the
/// syntax highlighting are always the same as the sent message. Folds are per editor, so it
/// adds its own mention creases.
pub(crate) struct StickyMessageEditor {
    message_index: usize,
    buffer_id: EntityId,
    buffer_version: clock::Global,
    /// True when the buffer holds the canonical message text, so canonical offsets are valid.
    is_canonical: bool,
    editor: Entity<Editor>,
    applied_search_highlights: Option<StickyUserMessageSearchHighlights>,
    _mention_creases: Vec<Option<Entity<LoadingContext>>>,
}

fn message_buffer(message_editor: &Entity<MessageEditor>, cx: &App) -> Option<Entity<Buffer>> {
    message_editor
        .read(cx)
        .editor()
        .read(cx)
        .buffer()
        .read(cx)
        .as_singleton()
}

impl StickyMessageEditor {
    /// True when this editor still shows `message_index` and its buffer did not change.
    pub(crate) fn is_current(
        this: Option<&Self>,
        message_index: usize,
        message_editor: &Entity<MessageEditor>,
        cx: &App,
    ) -> bool {
        let Some(this) = this else {
            return false;
        };
        let Some(buffer) = message_buffer(message_editor, cx) else {
            return false;
        };
        this.message_index == message_index
            && this.buffer_id == buffer.entity_id()
            && this.buffer_version == buffer.read(cx).version()
    }

    pub(crate) fn new(
        message_index: usize,
        message_editor: &Entity<MessageEditor>,
        content: Option<UserMessageContent>,
        workspace: WeakEntity<Workspace>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Self> {
        let buffer = message_buffer(message_editor, cx)?;
        let buffer_version = buffer.read(cx).version();
        let buffer_text = buffer.read(cx).text();

        let multi_buffer = cx.new(|cx| MultiBuffer::singleton(buffer.clone(), cx));
        let editor = cx.new(|cx| {
            let mut editor = Editor::new(
                EditorMode::AutoHeight {
                    min_lines: 1,
                    max_lines: None,
                },
                multi_buffer,
                None,
                window,
                cx,
            );
            editor.set_show_indent_guides(false, cx);
            editor.set_show_wrap_guides(false, cx);
            editor.set_soft_wrap();
            editor.disable_mouse_wheel_zoom();
            editor.set_read_only(true);
            editor
        });

        // Mention offsets are only valid while the buffer holds the canonical text. While the
        // user edits the message, the text shows without mention creases.
        let (text, mentions) = content
            .map(UserMessageContent::into_parts)
            .unwrap_or_default();
        let is_canonical = !text.is_empty() && *text == *buffer_text;
        let mut mention_creases = Vec::new();
        if is_canonical {
            for mention in mentions {
                let anchor = buffer.read(cx).anchor_before(mention.range.start);
                if let Some((_, tx, crease_entity)) = insert_crease_for_mention(
                    anchor,
                    mention.range.end - mention.range.start,
                    mention.uri.name().into(),
                    mention.uri.icon_path(cx),
                    mention.uri.tooltip_text(),
                    Some(mention.uri.clone()),
                    Some(workspace.clone()),
                    None,
                    editor.clone(),
                    window,
                    cx,
                ) {
                    // The mention content is already loaded, so end the loading state.
                    drop(tx);
                    mention_creases.push(crease_entity);
                }
            }
        }

        Some(Self {
            message_index,
            buffer_id: buffer.entity_id(),
            buffer_version,
            is_canonical,
            editor,
            applied_search_highlights: None,
            _mention_creases: mention_creases,
        })
    }

    /// Paints search matches. Does nothing when the highlights did not change.
    pub(crate) fn set_search_highlights(
        &mut self,
        search_highlights: Option<StickyUserMessageSearchHighlights>,
        cx: &mut App,
    ) {
        // The match ranges are offsets into the canonical text.
        let search_highlights = search_highlights.filter(|_| self.is_canonical);
        if self.applied_search_highlights == search_highlights {
            return;
        }
        self.editor
            .update(cx, |editor, cx| match &search_highlights {
                Some(highlights) => {
                    let snapshot = editor.buffer().read(cx).snapshot(cx);
                    let mut active_indices = collections::HashSet::default();
                    let ranges = highlights
                        .ranges
                        .iter()
                        .filter(|(range, _)| range.end <= snapshot.len().0)
                        .enumerate()
                        .map(|(index, (range, is_active))| {
                            if *is_active {
                                active_indices.insert(index);
                            }
                            snapshot.anchor_before(MultiBufferOffset(range.start))
                                ..snapshot.anchor_after(MultiBufferOffset(range.end))
                        })
                        .collect::<Vec<_>>();
                    editor.highlight_background(
                        HighlightKey::BufferSearchHighlights,
                        &ranges,
                        move |index, theme| {
                            if active_indices.contains(index) {
                                theme.colors().search_active_match_background
                            } else {
                                theme.colors().search_match_background
                            }
                        },
                        cx,
                    );
                }
                None => {
                    editor.clear_background_highlights(HighlightKey::BufferSearchHighlights, cx);
                }
            });
        self.applied_search_highlights = search_highlights;
    }

    /// Renders the editor with the same style as `MessageEditor`.
    pub(crate) fn render(&self, cx: &App) -> AnyElement {
        let settings = ThemeSettings::get_global(cx);
        let text_style = TextStyle {
            color: cx.theme().colors().text,
            font_family: settings.agent_buffer_font_family().clone(),
            font_fallbacks: settings.buffer_font.fallbacks.clone(),
            font_features: settings.buffer_font.features.clone(),
            font_size: settings.agent_buffer_font_size(cx).into(),
            font_weight: settings.buffer_font.weight,
            line_height: relative(settings.buffer_line_height.value()),
            ..Default::default()
        };
        div()
            .flex_1()
            .child(EditorElement::new(
                &self.editor,
                EditorStyle {
                    background: cx.theme().colors().editor_background,
                    local_player: cx.theme().players().local(),
                    text: text_style,
                    syntax: cx.theme().syntax().clone(),
                    inlay_hints_style: editor::make_inlay_hints_style(cx),
                    ..Default::default()
                },
            ))
            .into_any_element()
    }
}
