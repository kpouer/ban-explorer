//! Address search and reverse geocoding in the BAN.

use egui::Color32;
use egui_extras::{Column, TableBuilder};

use super::map::{MapView, Marker};
use crate::api::{Api, GEOCODAGE, Load};
use crate::model::FeatureCollection;
use crate::store::Store;

/// Seconds without typing before the request is sent.
const DEBOUNCE: f64 = 0.3;

#[derive(Default)]
pub struct AdressesTab {
    query: String,
    /// Restricts the search to this commune.
    commune: Option<usize>,
    /// Time of the last edit not yet sent.
    edited_at: Option<f64>,
    /// Replacing it drops the channel of the previous request, whose answer is thus ignored.
    results: Option<Load<FeatureCollection>>,
    map: Option<MapView>,
}

fn kind_label(kind: &str) -> &str {
    match kind {
        "housenumber" => "Numéro",
        "street" => "Rue",
        "locality" => "Lieu-dit",
        "municipality" => "Commune",
        other => other,
    }
}

/// The API rejects shorter queries and those not starting with a letter or a digit.
fn is_valid_query(query: &str) -> bool {
    (3..=200).contains(&query.chars().count())
        && query.chars().next().is_some_and(char::is_alphanumeric)
}

impl AdressesTab {
    pub fn restrict(&mut self, commune: usize) {
        self.commune = Some(commune);
        self.edited_at = Some(0.0);
        self.results = None;
    }

    fn search(&mut self, api: &Api, store: &Store) {
        let query = self.query.trim();
        if !is_valid_query(query) {
            self.results = None;
            return;
        }
        let mut parameters = vec![("q", query), ("limit", "20"), ("index", "address")];
        if let Some(i) = self.commune {
            parameters.push(("citycode", &store.communes[i].item.code));
        }
        self.results = Some(api.get(format!("{GEOCODAGE}/search"), &parameters));
    }

    fn reverse(&mut self, api: &Api, [lon, lat]: [f64; 2]) {
        self.edited_at = None;
        let (lon, lat) = (lon.to_string(), lat.to_string());
        self.results = Some(api.get(
            format!("{GEOCODAGE}/reverse"),
            &[
                ("lon", &lon),
                ("lat", &lat),
                ("limit", "10"),
                ("index", "address"),
            ],
        ));
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, api: &Api, store: &Store) {
        let now = ui.input(|i| i.time);
        ui.horizontal_wrapped(|ui| {
            ui.label("Adresse");
            let edit = egui::TextEdit::singleline(&mut self.query)
                .desired_width(400.0)
                .hint_text("8 boulevard du port");
            if ui.add(edit).changed() {
                self.edited_at = Some(now);
            }
            if let Some(i) = self.commune
                && ui
                    .button(format!("Commune : {} ✖", store.communes[i].item.nom))
                    .clicked()
            {
                self.commune = None;
                self.edited_at = Some(0.0);
            }
            ui.weak("Cliquer sur la carte pour trouver les adresses proches.");
        });

        if let Some(edited_at) = self.edited_at {
            let remaining = edited_at + DEBOUNCE - now;
            if remaining <= 0.0 {
                self.edited_at = None;
                self.search(api, store);
            } else {
                ui.request_repaint_after(std::time::Duration::from_secs_f64(remaining));
            }
        }

        let mut new_results = false;
        if let Some(results) = &mut self.results {
            let was_loading = results.ready().is_none();
            results.poll();
            new_results = was_loading && results.ready().is_some();
        }

        let map = self.map.get_or_insert_with(|| MapView::new(ui.ctx()));
        let features = self
            .results
            .as_ref()
            .and_then(Load::ready)
            .map_or(&[][..], |r| &r.features);
        if new_results && !features.is_empty() {
            let points = features.iter().map(|f| f.geometry.coordinates);
            // A margin keeps a single result from being shown at the maximum zoom.
            map.fit(points.flat_map(|[x, y]| [[x - 0.001, y - 0.001], [x + 0.001, y + 0.001]]));
        }

        let markers: Vec<_> = features
            .iter()
            .map(|f| Marker {
                position: f.geometry.coordinates,
                color: Color32::from_rgb(30, 100, 220),
                label: &f.properties.label,
            })
            .collect();
        let mut clicked_row = None;
        let clicked_map = egui::Panel::right("adresses_map")
            .resizable(true)
            .default_size(ui.available_width() * 0.45)
            .show(ui, |ui| map.show(ui, &markers, &[]))
            .inner;

        egui::CentralPanel::default().show(ui, |ui| match &self.results {
            None => {
                ui.weak("Saisir au moins 3 caractères.");
            }
            Some(Load::Loading(_)) => {
                ui.spinner();
            }
            Some(Load::Failed(error)) => {
                ui.colored_label(Color32::RED, error);
            }
            Some(Load::Ready(_)) => {
                ui.label(format!("{} résultat(s)", features.len()));
                TableBuilder::new(ui)
                    .striped(true)
                    .sense(egui::Sense::click())
                    .column(Column::initial(320.0).clip(true).resizable(true))
                    .column(Column::initial(90.0).clip(true).resizable(true))
                    .column(Column::initial(60.0).clip(true).resizable(true))
                    .column(Column::initial(160.0).clip(true).resizable(true))
                    .column(Column::initial(50.0).clip(true))
                    .header(22.0, |mut header| {
                        for title in ["Adresse", "Type", "CP", "Commune", "Score"] {
                            header.col(|ui| {
                                ui.strong(title);
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(18.0, features.len(), |mut row| {
                            let feature = &features[row.index()];
                            let address = &feature.properties;
                            let score = address
                                .score
                                .map_or(String::new(), |s| format!("{:.0} %", s * 100.0));
                            let commune = format!("{} ({})", address.city, address.citycode);
                            for text in [
                                address.label.as_str(),
                                kind_label(&address.kind),
                                &address.postcode,
                                &commune,
                                &score,
                            ] {
                                row.col(|ui| {
                                    ui.add(egui::Label::new(text).selectable(false));
                                });
                            }
                            if row.response().clicked() {
                                clicked_row = Some(feature.geometry.coordinates);
                            }
                        });
                    });
            }
        });

        if let Some([x, y]) = clicked_row {
            map.fit([[x - 0.001, y - 0.001], [x + 0.001, y + 0.001]]);
            ui.request_repaint();
        }
        if let Some(position) = clicked_map {
            self.reverse(api, position);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_rules() {
        assert!(is_valid_query("8 rue"));
        assert!(!is_valid_query("ab"));
        assert!(!is_valid_query("  - rue"));
    }
}
