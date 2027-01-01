use super::table::{Column, TableState, Value};
use super::{Action, Scope, filter_field, region_combo};
use crate::filter::{matches, normalize};
use crate::store::{Store, density};

const COLUMNS: &[Column] = &[
    Column {
        title: "Nom",
        width: 240.0,
        value: |s, i| Value::text(&s.departements[i].item.nom),
    },
    Column {
        title: "Code",
        width: 60.0,
        value: |s, i| Value::text(&s.departements[i].item.code),
    },
    Column {
        title: "Région",
        width: 200.0,
        value: |s, i| Value::text(s.region_name(&s.departements[i].item.code_region)),
    },
    Column {
        title: "Communes",
        width: 90.0,
        value: |s, i| {
            Value::Int(Some(
                s.departement_totals(&s.departements[i].item.code).communes,
            ))
        },
    },
    Column {
        title: "Population",
        width: 100.0,
        value: |s, i| {
            Value::Int(Some(
                s.departement_totals(&s.departements[i].item.code)
                    .population,
            ))
        },
    },
    Column {
        title: "Surface (km²)",
        width: 110.0,
        value: |s, i| {
            Value::Decimal(Some(
                s.departement_totals(&s.departements[i].item.code).surface / 100.0,
            ))
        },
    },
    Column {
        title: "Hab./km²",
        width: 80.0,
        value: |s, i| {
            let totals = s.departement_totals(&s.departements[i].item.code);
            Value::Decimal(density(totals.population, totals.surface))
        },
    },
];

#[derive(Default)]
pub struct DepartementsTab {
    nom: String,
    code: String,
    region: Option<String>,
    table: TableState,
}

impl DepartementsTab {
    pub fn ui(&mut self, ui: &mut egui::Ui, store: &Store) -> Option<Action> {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            changed |= filter_field(ui, "Nom", &mut self.nom, 160.0);
            changed |= filter_field(ui, "Code", &mut self.code, 60.0);
            changed |= region_combo(ui, store, &mut self.region);
            ui.weak("Cliquer sur une ligne pour voir ses communes.");
        });
        if changed {
            self.table.invalidate();
        }

        let nom = normalize(&self.nom);
        let code = self.code.trim().to_uppercase();
        self.table
            .refresh(store, COLUMNS, store.departements.len(), |i| {
                let departement = &store.departements[i];
                matches(&departement.key, &nom)
                    && departement.item.code.starts_with(&code)
                    && self
                        .region
                        .as_ref()
                        .is_none_or(|r| *r == departement.item.code_region)
            });
        self.table.show(ui, store, COLUMNS, None).map(|i| {
            Action::ShowCommunes(Scope::Departement(store.departements[i].item.code.clone()))
        })
    }
}
