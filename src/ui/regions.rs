use super::table::{Column, TableState, Value};
use super::{Action, Scope, filter_field};
use crate::filter::{matches, normalize};
use crate::store::{Store, density};

const COLUMNS: &[Column] = &[
    Column {
        title: "Nom",
        width: 260.0,
        value: |s, i| Value::text(&s.regions[i].item.nom),
    },
    Column {
        title: "Code",
        width: 60.0,
        value: |s, i| Value::text(&s.regions[i].item.code),
    },
    Column {
        title: "Communes",
        width: 90.0,
        value: |s, i| Value::Int(Some(s.region_totals(&s.regions[i].item.code).communes)),
    },
    Column {
        title: "Population",
        width: 100.0,
        value: |s, i| Value::Int(Some(s.region_totals(&s.regions[i].item.code).population)),
    },
    Column {
        title: "Surface (km²)",
        width: 110.0,
        value: |s, i| {
            Value::Decimal(Some(
                s.region_totals(&s.regions[i].item.code).surface / 100.0,
            ))
        },
    },
    Column {
        title: "Hab./km²",
        width: 80.0,
        value: |s, i| {
            let totals = s.region_totals(&s.regions[i].item.code);
            Value::Decimal(density(totals.population, totals.surface))
        },
    },
];

#[derive(Default)]
pub struct RegionsTab {
    nom: String,
    table: TableState,
}

impl RegionsTab {
    pub fn ui(&mut self, ui: &mut egui::Ui, store: &Store) -> Option<Action> {
        let mut changed = false;
        ui.horizontal(|ui| {
            changed |= filter_field(ui, "Nom", &mut self.nom, 160.0);
            ui.weak("Cliquer sur une ligne pour voir ses communes.");
        });
        if changed {
            self.table.invalidate();
        }

        let nom = normalize(&self.nom);
        self.table
            .refresh(store, COLUMNS, store.regions.len(), |i| {
                matches(&store.regions[i].key, &nom)
            });
        self.table
            .show(ui, store, COLUMNS, None)
            .map(|i| Action::ShowCommunes(Scope::Region(store.regions[i].item.code.clone())))
    }
}
