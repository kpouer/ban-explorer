use super::table::{Column, TableState, Value};
use super::{Action, Selection, departement_combo, filter_field, region_combo};
use crate::filter::{matches, normalize};
use crate::store::Store;

pub fn kind_label(kind: &str) -> &str {
    match kind {
        "commune-deleguee" => "Déléguée",
        "commune-associee" => "Associée",
        other => other,
    }
}

const COLUMNS: &[Column] = &[
    Column {
        title: "Nom",
        width: 240.0,
        value: |s, i| Value::text(&s.deleguees[i].item.nom),
    },
    Column {
        title: "Code",
        width: 60.0,
        value: |s, i| Value::text(&s.deleguees[i].item.code),
    },
    Column {
        title: "Type",
        width: 80.0,
        value: |s, i| Value::text(kind_label(&s.deleguees[i].item.kind)),
    },
    Column {
        title: "Chef-lieu",
        width: 240.0,
        value: |s, i| Value::text(s.commune_name(&s.deleguees[i].item.chef_lieu)),
    },
    Column {
        title: "Département",
        width: 150.0,
        value: |s, i| Value::text(s.departement_name(&s.deleguees[i].item.code_departement)),
    },
    Column {
        title: "Région",
        width: 170.0,
        value: |s, i| Value::text(s.region_name(&s.deleguees[i].item.code_region)),
    },
    Column {
        title: "Surface (km²)",
        width: 100.0,
        value: |s, i| Value::Decimal(s.deleguees[i].item.surface.map(|ha| ha / 100.0)),
    },
];

#[derive(Default)]
struct Filters {
    nom: String,
    code: String,
    chef_lieu: String,
    kind: Option<String>,
    departement: Option<String>,
    region: Option<String>,
}

impl Filters {
    fn predicate<'a>(&'a self, store: &'a Store) -> impl Fn(usize) -> bool + 'a {
        let nom = normalize(&self.nom);
        let code = self.code.trim().to_uppercase();
        let chef_lieu = normalize(&self.chef_lieu);
        move |i| {
            let deleguee = &store.deleguees[i];
            let item = &deleguee.item;
            matches(&deleguee.key, &nom)
                && item.code.starts_with(&code)
                && (chef_lieu.is_empty()
                    || store
                        .commune_index(&item.chef_lieu)
                        .is_some_and(|c| matches(&store.communes[c].key, &chef_lieu)))
                && self.kind.as_ref().is_none_or(|k| *k == item.kind)
                && self
                    .departement
                    .as_ref()
                    .is_none_or(|d| *d == item.code_departement)
                && self.region.as_ref().is_none_or(|r| *r == item.code_region)
        }
    }
}

#[derive(Default)]
pub struct DelegueesTab {
    filters: Filters,
    table: TableState,
}

impl DelegueesTab {
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        store: &Store,
        selection: Option<Selection>,
    ) -> Option<Action> {
        let filters = &mut self.filters;
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            changed |= filter_field(ui, "Nom", &mut filters.nom, 160.0);
            changed |= filter_field(ui, "Code", &mut filters.code, 60.0);
            changed |= filter_field(ui, "Chef-lieu", &mut filters.chef_lieu, 160.0);
            ui.label("Type");
            for (value, label) in [
                (None, "Tous"),
                (Some("commune-deleguee"), "Déléguées"),
                (Some("commune-associee"), "Associées"),
            ] {
                changed |= ui
                    .selectable_value(&mut filters.kind, value.map(str::to_owned), label)
                    .changed();
            }
            changed |= departement_combo(ui, store, &mut filters.departement);
            changed |= region_combo(ui, store, &mut filters.region);
            if ui.button("Réinitialiser").clicked() {
                *filters = Filters::default();
                changed = true;
            }
        });
        if changed {
            self.table.invalidate();
        }

        self.table.refresh(
            store,
            COLUMNS,
            store.deleguees.len(),
            self.filters.predicate(store),
        );
        let selected = match selection {
            Some(Selection::Deleguee(i)) => Some(i),
            _ => None,
        };
        self.table
            .show(ui, store, COLUMNS, selected)
            .map(|i| Action::Select(Selection::Deleguee(i)))
    }
}
