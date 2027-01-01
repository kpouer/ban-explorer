//! Figures computed once from the whole data set.

use super::table::{decimal, group_thousands};
use super::{Action, Selection};
use crate::store::{Store, density};

const TOP: usize = 10;
const CARD_WIDTH: f32 = 300.0;
const CARD_MARGIN: f32 = 6.0;

/// A titled ranking of communes, with the value shown next to each one.
struct Ranking {
    title: &'static str,
    entries: Vec<(usize, String)>,
}

pub struct Stats {
    totals: Vec<(&'static str, String)>,
    rankings: Vec<Ranking>,
    homonyms: Vec<(String, usize)>,
}

/// The `TOP` first communes having a value, ordered by it.
fn ranking(
    title: &'static str,
    store: &Store,
    value: impl Fn(usize) -> Option<f64>,
    largest: bool,
    format: impl Fn(f64) -> String,
) -> Ranking {
    let mut values: Vec<(usize, f64)> = (0..store.communes.len())
        .filter_map(|i| value(i).map(|v| (i, v)))
        .collect();
    values.sort_by(|a, b| {
        let ordering = a.1.total_cmp(&b.1);
        if largest {
            ordering.reverse()
        } else {
            ordering
        }
    });
    Ranking {
        title,
        entries: values
            .into_iter()
            .take(TOP)
            .map(|(i, v)| (i, format(v)))
            .collect(),
    }
}

impl Stats {
    pub fn new(store: &Store) -> Self {
        let population_total: u64 = store
            .communes
            .iter()
            .filter_map(|c| c.item.population)
            .sum();
        let totals = [
            ("Communes", store.communes.len() as u64),
            (
                "Communes déléguées et associées",
                store.deleguees.len() as u64,
            ),
            ("Départements", store.departements.len() as u64),
            ("Régions", store.regions.len() as u64),
            ("Intercommunalités", store.epcis.len() as u64),
            ("Population totale", population_total),
        ]
        .into_iter()
        .map(|(label, n)| (label, group_thousands(n)))
        .collect();

        let commune = |i: usize| &store.communes[i].item;
        let population = |i| commune(i).population.map(|p| p as f64);
        let surface = |i| commune(i).surface.map(|ha| ha / 100.0);
        // Uninhabited communes would fill the lowest densities.
        let densite = |i| {
            let c = commune(i);
            c.population
                .filter(|p| *p > 0)
                .zip(c.surface)
                .and_then(|(p, ha)| density(p, ha))
        };
        let length = |i| Some(commune(i).nom.chars().count() as f64);
        let count = |v: f64| group_thousands(v as u64);
        let km2 = |v| format!("{} km²", decimal(v));
        let per_km2 = |v| format!("{} hab./km²", decimal(v));
        let letters = |v: f64| format!("{} caractères", v as u64);

        let rankings = vec![
            ranking("Les plus peuplées", store, population, true, count),
            ranking("Les moins peuplées", store, population, false, count),
            ranking("Les plus denses", store, densite, true, per_km2),
            ranking(
                "Les moins denses (habitées)",
                store,
                densite,
                false,
                per_km2,
            ),
            ranking("Les plus étendues", store, surface, true, km2),
            ranking("Les plus petites", store, surface, false, km2),
            ranking("Les noms les plus longs", store, length, true, letters),
            ranking("Les noms les plus courts", store, length, false, letters),
        ];

        Self {
            totals,
            rankings,
            homonyms: store
                .homonyms(TOP)
                .into_iter()
                .map(|(name, n)| (name.to_owned(), n))
                .collect(),
        }
    }

    pub fn ui(&self, ui: &mut egui::Ui, store: &Store) -> Option<Action> {
        let mut action = None;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                egui::Grid::new("totals").striped(true).show(ui, |ui| {
                    for (label, value) in &self.totals {
                        ui.label(*label);
                        ui.strong(value);
                        ui.end_row();
                    }
                });
                ui.separator();
                // egui cannot wrap frames by itself, as their width is only known once drawn:
                // the number of cards per row is computed from the available width.
                let spacing = ui.spacing().item_spacing.x;
                let outer_width = CARD_WIDTH + 2.0 * CARD_MARGIN + spacing;
                let columns = ((ui.available_width() / outer_width) as usize).max(1);
                // One card per ranking, and one for the homonyms.
                let cards: Vec<usize> = (0..=self.rankings.len()).collect();
                for row in cards.chunks(columns) {
                    ui.horizontal_top(|ui| {
                        for &card in row {
                            egui::Frame::group(ui.style())
                                .inner_margin(CARD_MARGIN)
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                        ui.set_width(CARD_WIDTH);
                                        match self.rankings.get(card) {
                                            Some(ranking) => {
                                                ranking_card(ui, store, ranking, &mut action)
                                            }
                                            None => self.homonyms_card(ui),
                                        }
                                    });
                                });
                        }
                    });
                }
            });
        action
    }

    fn homonyms_card(&self, ui: &mut egui::Ui) {
        ui.strong("Noms les plus portés");
        for (name, n) in &self.homonyms {
            ui.label(format!("{name} : {n} communes"));
        }
    }
}

fn ranking_card(ui: &mut egui::Ui, store: &Store, ranking: &Ranking, action: &mut Option<Action>) {
    ui.strong(ranking.title);
    for (i, value) in &ranking.entries {
        let commune = &store.communes[*i].item;
        let name = format!("{} ({})", commune.nom, commune.code_departement);
        ui.horizontal_wrapped(|ui| {
            if ui.link(name).clicked() {
                *action = Some(Action::Select(Selection::Commune(*i)));
            }
            ui.weak(value);
        });
    }
}
