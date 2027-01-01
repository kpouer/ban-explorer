use super::table::{Column, TableState, Value};
use super::{Action, Scope, departement_combo, filter_field};
use crate::filter::{matches, normalize};
use crate::store::Store;

const COLUMNS: &[Column] = &[
    Column {
        title: "Nom",
        width: 380.0,
        value: |s, i| Value::text(&s.epcis[i].item.nom),
    },
    Column {
        title: "SIREN",
        width: 90.0,
        value: |s, i| Value::text(&s.epcis[i].item.code),
    },
    Column {
        title: "Départements",
        width: 110.0,
        value: |s, i| Value::Text(s.epcis[i].item.codes_departements.join(", ").into()),
    },
    Column {
        title: "Communes",
        width: 90.0,
        value: |s, i| Value::Int(Some(s.epci_totals(&s.epcis[i].item.code).communes)),
    },
    Column {
        title: "Population",
        width: 100.0,
        value: |s, i| Value::Int(s.epcis[i].item.population),
    },
];

#[derive(Default)]
pub struct EpcisTab {
    nom: String,
    siren: String,
    departement: Option<String>,
    table: TableState,
}

impl EpcisTab {
    pub fn ui(&mut self, ui: &mut egui::Ui, store: &Store) -> Option<Action> {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            changed |= filter_field(ui, "Nom", &mut self.nom, 200.0);
            changed |= filter_field(ui, "SIREN", &mut self.siren, 90.0);
            changed |= departement_combo(ui, store, &mut self.departement);
            ui.weak("Cliquer sur une ligne pour voir ses communes.");
        });
        if changed {
            self.table.invalidate();
        }

        let nom = normalize(&self.nom);
        let siren = self.siren.trim();
        self.table.refresh(store, COLUMNS, store.epcis.len(), |i| {
            let epci = &store.epcis[i];
            matches(&epci.key, &nom)
                && epci.item.code.starts_with(siren)
                && self
                    .departement
                    .as_ref()
                    .is_none_or(|d| epci.item.codes_departements.contains(d))
        });
        self.table
            .show(ui, store, COLUMNS, None)
            .map(|i| Action::ShowCommunes(Scope::Epci(store.epcis[i].item.code.clone())))
    }
}
