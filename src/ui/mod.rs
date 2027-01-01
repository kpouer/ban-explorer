//! One module per tab, plus the shared widgets.

pub mod adresses;
pub mod communes;
pub mod deleguees;
pub mod departements;
pub mod detail;
pub mod epcis;
pub mod map;
pub mod regions;
pub mod stats;
pub mod table;

use crate::store::Store;

/// What the user asked for by clicking somewhere.
pub enum Action {
    Select(Selection),
    /// Open the communes table restricted to a département, region or EPCI.
    ShowCommunes(Scope),
    /// Open the address search restricted to a commune.
    SearchAddresses(usize),
}

/// Index of the item shown in the detail panel.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    Commune(usize),
    Deleguee(usize),
}

pub enum Scope {
    Departement(String),
    Region(String),
    Epci(String),
}

/// A text filter field. Returns true when edited.
pub fn filter_field(ui: &mut egui::Ui, label: &str, value: &mut String, width: f32) -> bool {
    ui.label(label);
    ui.add(egui::TextEdit::singleline(value).desired_width(width))
        .changed()
}

/// A combo box over `(code, name)` pairs, with an "all" entry. Returns true when changed.
pub fn code_combo<'a>(
    ui: &mut egui::Ui,
    label: &str,
    selected: &mut Option<String>,
    entries: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> bool {
    let entries: Vec<_> = entries.into_iter().collect();
    let text = selected
        .as_deref()
        .and_then(|code| entries.iter().find(|(c, _)| *c == code))
        .map_or_else(
            || "Tous".to_owned(),
            |(code, name)| format!("{code} – {name}"),
        );
    let mut changed = false;
    ui.label(label);
    egui::ComboBox::from_id_salt(label)
        .selected_text(text)
        .width(180.0)
        .show_ui(ui, |ui| {
            changed |= ui.selectable_value(selected, None, "Tous").changed();
            for (code, name) in entries {
                changed |= ui
                    .selectable_value(selected, Some(code.to_owned()), format!("{code} – {name}"))
                    .changed();
            }
        });
    changed
}

pub fn departement_combo(ui: &mut egui::Ui, store: &Store, selected: &mut Option<String>) -> bool {
    code_combo(ui, "Département", selected, store.departement_codes())
}

pub fn region_combo(ui: &mut egui::Ui, store: &Store, selected: &mut Option<String>) -> bool {
    let mut regions: Vec<_> = store
        .regions
        .iter()
        .map(|r| (r.item.code.as_str(), r.item.nom.as_str()))
        .collect();
    regions.sort_by_key(|(_, name)| *name);
    code_combo(ui, "Région", selected, regions)
}
