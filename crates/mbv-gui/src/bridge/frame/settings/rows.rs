//! The F2 rows of a settings page (`add-gui-settings-screen` design D9): each
//! row's stable setting name, its label, how it is edited, its value text, its
//! toggle flag, and its choice list once loaded.

use crate::gui_core::GuiSettingsRowProjection;

use crate::bridge::settings::GuiChoicesKind;

/// One F2 row (design D9).
#[derive(Debug, Clone, PartialEq)]
pub struct GuiSettingRow {
    /// The setting's stable wire name: the `activate` command's `setting`.
    pub key: String,
    /// The row's label.
    pub label: String,
    /// How the row is edited.
    pub kind: GuiSettingRowKind,
    /// The value's text, as the TUI paints it.
    pub value: String,
    /// The toggle's flag. `None` for a row that is no toggle.
    pub flag: Option<bool>,
    /// A choice list's choices once its load lands (row 5.1), and `None`
    /// otherwise.
    pub choices: Option<Vec<GuiSettingChoice>>,
    /// The kind the row's `applyChoices` names (design D11 *Choice kind*), so
    /// the window reads it here and never derives it from `key`. `None` for a
    /// row that is no choice list.
    pub choices_kind: Option<GuiChoicesKind>,
    /// The values a pick row lists (design D13), and `None` for a row that is
    /// no pick. The `setValue` command accepts only one of these.
    pub values: Option<Vec<String>>,
}

impl From<&GuiSettingsRowProjection> for GuiSettingRow {
    fn from(row: &GuiSettingsRowProjection) -> Self {
        Self {
            key: row.key.name().to_string(),
            label: row.label.clone(),
            kind: GuiSettingRowKind::from(row.kind),
            value: row.value.clone(),
            flag: row.flag,
            choices: row
                .choices
                .as_ref()
                .map(|choices| choices.iter().map(GuiSettingChoice::from).collect()),
            choices_kind: row.choices_kind.map(GuiChoicesKind::from),
            values: row.values.clone(),
        }
    }
}

/// How an F2 row is edited (design D9, D13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiSettingRowKind {
    Toggle,
    Cycle,
    Stepper,
    Pick,
    ChoiceList,
    Action,
    Info,
}

impl From<crate::gui_core::GuiSettingsRowKind> for GuiSettingRowKind {
    fn from(kind: crate::gui_core::GuiSettingsRowKind) -> Self {
        match kind {
            crate::gui_core::GuiSettingsRowKind::Toggle => Self::Toggle,
            crate::gui_core::GuiSettingsRowKind::Cycle => Self::Cycle,
            crate::gui_core::GuiSettingsRowKind::Stepper => Self::Stepper,
            crate::gui_core::GuiSettingsRowKind::Pick => Self::Pick,
            crate::gui_core::GuiSettingsRowKind::ChoiceList => Self::ChoiceList,
            crate::gui_core::GuiSettingsRowKind::Action => Self::Action,
            crate::gui_core::GuiSettingsRowKind::Info => Self::Info,
        }
    }
}

/// One choice of a choice-list row (design D9): `id` is the value the apply
/// command sends back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiSettingChoice {
    pub id: String,
    pub label: String,
    pub selected: bool,
}

impl From<&crate::gui_core::GuiSettingsChoiceProjection> for GuiSettingChoice {
    fn from(choice: &crate::gui_core::GuiSettingsChoiceProjection) -> Self {
        Self {
            id: choice.id.clone(),
            label: choice.label.clone(),
            selected: choice.selected,
        }
    }
}
