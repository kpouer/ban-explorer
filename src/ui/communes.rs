use super::table::{Column, TableState, Value};
use super::{Action, Scope, Selection, departement_combo, filter_field, region_combo};
use crate::filter::{matches, normalize};
use crate::store::{Store, density};

const COLUMNS: &[Column] = &[
    Column {
        title: "Nom",
        width: 240.0,
        value: |s, i| Value::text(&s.communes[i].item.nom),
    },
    Column {
        title: "INSEE",
        width: 60.0,
        value: |s, i| Value::text(&s.communes[i].item.code),
    },
    Column {
        title: "Codes postaux",
        width: 110.0,
        value: |s, i| Value::Text(s.communes[i].item.codes_postaux.join(", ").into()),
    },
    Column {
        title: "Département",
        width: 150.0,
        value: |s, i| Value::text(s.departement_name(&s.communes[i].item.code_departement)),
    },
    Column {
        title: "Région",
        width: 170.0,
        value: |s, i| Value::text(s.region_name(&s.communes[i].item.code_region)),
    },
    Column {
        title: "Population",
        width: 90.0,
        value: |s, i| Value::Int(s.communes[i].item.population),
    },
    Column {
        title: "Surface (km²)",
        width: 100.0,
        value: |s, i| Value::Decimal(s.communes[i].item.surface.map(|ha| ha / 100.0)),
    },
    Column {
        title: "Hab./km²",
        width: 80.0,
        value: |s, i| {
            let commune = &s.communes[i].item;
            Value::Decimal(
                commune
                    .population
                    .zip(commune.surface)
                    .and_then(|(p, ha)| density(p, ha)),
            )
        },
    },
];

#[derive(Default)]
struct Filters {
    nom: String,
    code: String,
    code_postal: String,
    departement: Option<String>,
    region: Option<String>,
    epci: Option<String>,
    population_min: String,
    population_max: String,
}

impl Filters {
    fn predicate<'a>(&'a self, store: &'a Store) -> impl Fn(usize) -> bool + 'a {
        let nom = normalize(&self.nom);
        let code = self.code.trim().to_uppercase();
        let code_postal = self.code_postal.trim();
        let min: Option<u64> = self.population_min.trim().parse().ok();
        let max: Option<u64> = self.population_max.trim().parse().ok();
        move |i| {
            let commune = &store.communes[i];
            let item = &commune.item;
            matches(&commune.key, &nom)
                && item.code.starts_with(&code)
                && (code_postal.is_empty()
                    || item
                        .codes_postaux
                        .iter()
                        .any(|c| c.starts_with(code_postal)))
                && self
                    .departement
                    .as_ref()
                    .is_none_or(|d| *d == item.code_departement)
                && self.region.as_ref().is_none_or(|r| *r == item.code_region)
                && self
                    .epci
                    .as_ref()
                    .is_none_or(|e| item.code_epci.as_ref() == Some(e))
                && min.is_none_or(|min| item.population.is_some_and(|p| p >= min))
                && max.is_none_or(|max| item.population.is_some_and(|p| p <= max))
        }
    }
}

#[derive(Default)]
pub struct CommunesTab {
    filters: Filters,
    table: TableState,
}

impl CommunesTab {
    /// Replaces all the filters by a single geographic restriction.
    pub fn restrict(&mut self, scope: Scope) {
        self.filters = Filters::default();
        match scope {
            Scope::Departement(code) => self.filters.departement = Some(code),
            Scope::Region(code) => self.filters.region = Some(code),
            Scope::Epci(code) => self.filters.epci = Some(code),
        }
        self.table.invalidate();
    }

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
            changed |= filter_field(ui, "INSEE", &mut filters.code, 60.0);
            changed |= filter_field(ui, "Code postal", &mut filters.code_postal, 60.0);
            changed |= departement_combo(ui, store, &mut filters.departement);
            changed |= region_combo(ui, store, &mut filters.region);
            changed |= filter_field(ui, "Population min", &mut filters.population_min, 70.0);
            changed |= filter_field(ui, "max", &mut filters.population_max, 70.0);
            if let Some(epci) = &filters.epci
                && ui
                    .button(format!("EPCI : {} ✖", store.epci_name(epci)))
                    .clicked()
            {
                filters.epci = None;
                changed = true;
            }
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
            store.communes.len(),
            self.filters.predicate(store),
        );
        let selected = match selection {
            Some(Selection::Commune(i)) => Some(i),
            _ => None,
        };
        self.table
            .show(ui, store, COLUMNS, selected)
            .map(|i| Action::Select(Selection::Commune(i)))
    }
}
