//! Side panel describing the selected commune, with its map.

use egui::Color32;

use super::deleguees::kind_label;
use super::map::{MapView, Marker};
use super::table::{decimal, group_thousands};
use super::{Action, Selection};
use crate::api::{Api, GEO, Load};
use crate::model;
use crate::store::{Store, density};

pub struct DetailPanel {
    selection: Selection,
    detail: Load<model::Detail>,
    /// Whether the map has been framed on the outline once downloaded.
    framed: bool,
}

fn fetch(api: &Api, store: &Store, selection: Selection) -> Load<model::Detail> {
    match selection {
        Selection::Commune(i) => api.get(
            format!("{GEO}/communes/{}", store.communes[i].item.code),
            &[("fields", "mairie,contour,anciensCodes")],
        ),
        Selection::Deleguee(i) => {
            let deleguee = &store.deleguees[i].item;
            api.get(
                format!("{GEO}/communes_associees_deleguees/{}", deleguee.code),
                &[("fields", "contour"), ("type", &deleguee.kind)],
            )
        }
    }
}

fn centre(store: &Store, selection: Selection) -> Option<[f64; 2]> {
    let point = match selection {
        Selection::Commune(i) => &store.communes[i].item.centre,
        Selection::Deleguee(i) => &store.deleguees[i].item.centre,
    };
    point.as_ref().map(|p| p.coordinates)
}

/// A "label : value" line, wrapping at the width of the panel.
fn row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.weak(format!("{label} :"));
        ui.strong(value);
    });
}

fn surface_text(hectares: Option<f64>) -> String {
    hectares.map_or("–".to_owned(), |ha| {
        format!("{} km²", decimal(ha / 100.0))
    })
}

impl DetailPanel {
    pub fn new(api: &Api, store: &Store, selection: Selection, map: &mut MapView) -> Self {
        if let Some([x, y]) = centre(store, selection) {
            map.fit([[x - 0.02, y - 0.02], [x + 0.02, y + 0.02]]);
        }
        Self {
            selection,
            detail: fetch(api, store, selection),
            framed: false,
        }
    }

    pub fn selection(&self) -> Selection {
        self.selection
    }

    /// Returns an action, and whether the panel must be closed.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        api: &Api,
        store: &Store,
        map: &mut MapView,
    ) -> (Option<Action>, bool) {
        self.detail.poll();
        if !self.framed
            && let Some(contour) = self.detail.ready().and_then(|d| d.contour.as_ref())
        {
            map.fit(contour.rings().into_iter().flatten().copied());
            self.framed = true;
        }

        let mut action = None;
        let mut close = false;
        ui.horizontal(|ui| {
            let name = match self.selection {
                Selection::Commune(i) => &store.communes[i].item.nom,
                Selection::Deleguee(i) => &store.deleguees[i].item.nom,
            };
            close = ui.button("✖").on_hover_text("Fermer").clicked();
            ui.add(egui::Label::new(egui::RichText::new(name).heading()).wrap());
        });

        let height = ui.available_height() * 0.55;
        egui::ScrollArea::vertical()
            .max_height(height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                self.fields(ui, store, &mut action);
                match &self.detail {
                    Load::Loading(_) => {
                        ui.spinner();
                    }
                    Load::Failed(error) => {
                        ui.colored_label(Color32::RED, error);
                        if ui.button("Réessayer").clicked() {
                            self.detail = fetch(api, store, self.selection);
                        }
                    }
                    Load::Ready(detail) => {
                        if !detail.anciens_codes.is_empty() {
                            ui.label(format!(
                                "Anciens codes : {}",
                                detail.anciens_codes.join(", ")
                            ));
                        }
                    }
                }
                if let Selection::Commune(i) = self.selection {
                    let deleguees = store.deleguees_of(&store.communes[i].item.code);
                    if !deleguees.is_empty() {
                        ui.separator();
                        ui.strong("Communes déléguées et associées");
                        for &d in deleguees {
                            let deleguee = &store.deleguees[d].item;
                            let text = format!("{} ({})", deleguee.nom, kind_label(&deleguee.kind));
                            if ui.link(text).clicked() {
                                action = Some(Action::Select(Selection::Deleguee(d)));
                            }
                        }
                    }
                    if ui.button("Chercher des adresses").clicked() {
                        action = Some(Action::SearchAddresses(i));
                    }
                }
            });

        ui.separator();
        self.map_ui(ui, store, map);
        (action, close)
    }

    fn fields(&self, ui: &mut egui::Ui, store: &Store, action: &mut Option<Action>) {
        match self.selection {
            Selection::Commune(i) => {
                let commune = &store.communes[i].item;
                row(ui, "Code INSEE", &commune.code);
                row(ui, "Codes postaux", &commune.codes_postaux.join(", "));
                row(ui, "SIREN", commune.siren.as_deref().unwrap_or("–"));
                row(
                    ui,
                    "Département",
                    store.departement_name(&commune.code_departement),
                );
                row(ui, "Région", store.region_name(&commune.code_region));
                let epci = commune.code_epci.as_deref();
                row(ui, "EPCI", epci.map_or("–", |code| store.epci_name(code)));
                let population = commune.population.map(group_thousands);
                row(ui, "Population", population.as_deref().unwrap_or("–"));
                row(ui, "Surface", &surface_text(commune.surface));
                if let Some(d) = commune
                    .population
                    .zip(commune.surface)
                    .and_then(|(p, ha)| density(p, ha))
                {
                    row(ui, "Densité", &format!("{} hab./km²", decimal(d)));
                }
            }
            Selection::Deleguee(i) => {
                let deleguee = &store.deleguees[i].item;
                row(ui, "Code", &deleguee.code);
                row(ui, "Type", kind_label(&deleguee.kind));
                ui.horizontal_wrapped(|ui| {
                    ui.weak("Chef-lieu :");
                    let name = store.commune_name(&deleguee.chef_lieu);
                    if ui.link(name).clicked()
                        && let Some(c) = store.commune_index(&deleguee.chef_lieu)
                    {
                        *action = Some(Action::Select(Selection::Commune(c)));
                    }
                });
                row(
                    ui,
                    "Département",
                    store.departement_name(&deleguee.code_departement),
                );
                row(ui, "Région", store.region_name(&deleguee.code_region));
                let epci = deleguee.code_epci.as_deref();
                row(ui, "EPCI", epci.map_or("–", |code| store.epci_name(code)));
                row(ui, "Surface", &surface_text(deleguee.surface));
            }
        }
    }

    fn map_ui(&self, ui: &mut egui::Ui, store: &Store, map: &mut MapView) {
        let detail = self.detail.ready();
        let mut markers = Vec::new();
        if let Some(position) = centre(store, self.selection) {
            markers.push(Marker {
                position,
                color: Color32::from_rgb(30, 100, 220),
                label: "Centre",
            });
        }
        if let Some(mairie) = detail.and_then(|d| d.mairie.as_ref()) {
            markers.push(Marker {
                position: mairie.coordinates,
                color: Color32::from_rgb(220, 120, 0),
                label: "Mairie",
            });
        }
        let rings = detail
            .and_then(|d| d.contour.as_ref())
            .map_or_else(Vec::new, model::Geometry::rings);
        map.show(ui, &markers, &rings);
    }
}
