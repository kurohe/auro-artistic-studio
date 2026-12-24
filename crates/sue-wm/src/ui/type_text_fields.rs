//! Text and search fields.

use super::*;

// ----- Text and search fields -------------------------------------------------

/// A field of one line of text. Made by [`text_field`] and
/// [`search_field`].
#[must_use = "a field is drawn by `show`"]
pub struct TextField<'a> {
    pub(super) salt: IdSalt,
    pub(super) text: &'a mut String,
    pub(super) hint: &'a str,
    pub(super) label: &'a str,
    pub(super) enabled: bool,
    pub(super) width: Option<f32>,
    pub(super) password: bool,
    pub(super) search: bool,
    pub(super) lines: usize,
}

/// A field that holds one line of `text`. `salt` names it among the
/// controls of its `Ui`.
pub fn text_field(salt: impl AsIdSalt, text: &mut String) -> TextField<'_> {
    TextField {
        salt: IdSalt::new(salt),
        text,
        hint: "",
        label: "",
        enabled: true,
        width: None,
        password: false,
        search: false,
        lines: 1,
    }
}

/// A field to search with: a magnifier before what is typed, and a
/// button that clears it while it holds anything.
pub fn search_field(salt: impl AsIdSalt, text: &mut String) -> TextField<'_> {
    TextField {
        search: true,
        ..text_field(salt, text)
    }
}

impl<'a> TextField<'a> {
    /// Shows `hint` in the field while it is empty.
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = hint;
        self
    }

    /// The name assistive technology reads out for it, where no label
    /// beside it says what it is for. The hint is read out otherwise.
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = label;
        self
    }

    /// Whether it can be used. A field that cannot is grayed and takes
    /// neither typing nor focus.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Makes it `width` wide. Without it, it is as wide as the room it is
    /// shown in.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Shows dots for what is typed.
    pub fn password(mut self, password: bool) -> Self {
        self.password = password;
        self
    }

    /// Makes it a field of several lines, `lines` tall, for a note or a
    /// summary: Enter starts a new line, the text wraps at its width, and
    /// it grows past `lines` as more is written. 1 (the default) is a
    /// field of one line. A search field stays one line.
    pub fn lines(mut self, lines: usize) -> Self {
        self.lines = lines.max(1);
        self
    }

    /// How many lines it shows: more than one only for a field asked to
    /// hold several and that is not a search field.
    pub(super) fn shown_lines(&self) -> usize {
        if self.search { 1 } else { self.lines }
    }

    /// The height of a field of `lines` lines: a control's height for one,
    /// and room for each line and the field's padding for more.
    pub(super) fn height(ui: &Ui, theme: &Theme, density: Density, lines: usize) -> f32 {
        if lines <= 1 {
            return density.control_height();
        }
        let row = ui.fonts_mut(|fonts| fonts.row_height(&theme.text_font(TextRole::Body)));
        let pad = side_padding(theme, density) / 2.0;
        (row * lines as f32 + pad * 2.0)
            .max(density.control_height())
            .ceil()
    }

    /// Shows it in the layout of `ui`. The response is that of the text:
    /// `changed()` when something was typed or cleared, `lost_focus()`
    /// when typing ended (with Enter, Tab, a click elsewhere or Escape).
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> Response {
        let density = Density::of(ui);
        let width = field_width(ui, self.width, density);
        let lines = self.shown_lines();
        let mut height = Self::height(ui, theme, density, lines);
        if lines > 1 {
            // A field of several lines grows with what it holds: last
            // frame's height of the text, kept under its id.
            let grown: Option<f32> =
                ui.data(|data| data.get_temp(control_id(ui, self.salt).with("sue-grown")));
            height = height.max(grown.unwrap_or(0.0));
        }
        let rect = ui.allocate_space(vec2(width, height)).1;
        self.show_at(ui, rect, theme)
    }

    /// Shows it at `rect`, where the caller lays things out by hand.
    pub fn show_at(self, ui: &mut Ui, rect: Rect, theme: &Theme) -> Response {
        let density = Density::of(ui);
        let id = control_id(ui, self.salt);
        let enabled = self.enabled && ui.is_enabled();
        let body = ui.painter().add(Shape::Noop);
        let clearable = self.search && enabled && !self.text.is_empty();
        let trailing = if clearable { rect.height() } else { 0.0 };
        let (left, right) = text_margins(rect, theme, density, self.search, trailing);
        let rest = Look {
            enabled,
            ..Look::REST
        };
        let fill = body_fill(theme, Body::Inset, rest);
        let hint = RichText::new(self.hint).color(quiet_ink(theme, rest, fill));
        let lines = self.shown_lines();
        let edit = if lines > 1 {
            let pad = edit_margin(side_padding(theme, density) / 2.0, 0.0).left;
            let mut margin = edit_margin(left, right);
            margin.top = pad;
            margin.bottom = pad;
            TextEdit::multiline(&mut *self.text)
                .frame(Frame::NONE.inner_margin(margin))
                .desired_rows(lines)
                .align(Align2::LEFT_TOP)
        } else {
            TextEdit::singleline(&mut *self.text)
                .frame(Frame::NONE.inner_margin(edit_margin(left, right)))
                .align(Align2::LEFT_CENTER)
        };
        let edit = edit
            .id(id)
            .font(theme.text_font(TextRole::Body))
            .text_color(field_ink(theme, rest))
            .hint_text(hint)
            .password(self.password)
            .interactive(enabled)
            .desired_width(rect.width());
        let shown = ui.put(rect, edit);
        if lines > 1 {
            let grown = shown.rect.height();
            ui.data_mut(|data| data.insert_temp(id.with("sue-grown"), grown));
        }
        let mut response = shown.with_new_rect(rect);
        let look = Look::of(ui, &response, enabled, response.has_focus());
        let look = Look { focus: 0.0, ..look };
        ui.painter()
            .set(body, body_shape(theme, rect, Body::Inset, look));
        if self.search {
            icons::paint(
                ui.painter(),
                leading_square(rect, theme, density),
                Icon::Search,
                quiet_ink(theme, look, fill),
            );
        }
        if clearable {
            let square = trailing_square(rect);
            let clear = ui.interact(square, id.with("sue-clear"), Sense::CLICK);
            let hover = motion::hover_t(ui.ctx(), clear.id, clear.hovered());
            paint_clear(
                ui.painter(),
                square.shrink(square.height() * 0.2),
                theme,
                hover,
                quiet_ink(theme, look, fill),
            );
            let name = tr!("field-clear");
            clear.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
            if clear.clicked() {
                self.text.clear();
                response.mark_changed();
                ui.memory_mut(|memory| memory.request_focus(id));
            }
        }
        if !self.label.is_empty() {
            let (label, text) = (self.label, self.text.clone());
            response.widget_info(|| {
                let mut info = WidgetInfo::labeled(Role::TextInput, enabled, label);
                info.current_text_value = Some(text.clone());
                info
            });
        }
        response
    }
}
