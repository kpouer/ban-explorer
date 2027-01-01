//! Loading of the reference data, then tabs and detail panel.

use egui::Color32;
use serde::de::DeserializeOwned;

use crate::api::{Api, GEO, Load};
use crate::model::{Commune, Deleguee, Departement, Epci, Region};
use crate::store::Store;
use crate::ui::adresses::AdressesTab;
use crate::ui::communes::CommunesTab;
use crate::ui::deleguees::DelegueesTab;
use crate::ui::departements::DepartementsTab;
use crate::ui::detail::DetailPanel;
use crate::ui::epcis::EpcisTab;
use crate::ui::map::MapView;
use crate::ui::regions::RegionsTab;
use crate::ui::stats::Stats;
use crate::ui::{Action, Selection};

#[derive(Clone, Copy, Default, PartialEq)]
enum Tab {
    #[default]
    Communes,
    Deleguees,
    Departements,
    Regions,
    Epcis,
    Stats,
    Adresses,
}

const TABS: [(Tab, &str); 7] = [
    (Tab::Communes, "Communes"),
    (Tab::Deleguees, "Déléguées / associées"),
    (Tab::Departements, "Départements"),
    (Tab::Regions, "Régions"),
    (Tab::Epcis, "Intercommunalités"),
    (Tab::Stats, "Statistiques"),
    (Tab::Adresses, "Adresses"),
];

struct Loading {
    communes: Load<Vec<Commune>>,
    deleguees: Load<Vec<Deleguee>>,
    departements: Load<Vec<Departement>>,
    regions: Load<Vec<Region>>,
    epcis: Load<Vec<Epci>>,
}

fn fetch_list<T>(api: &Api, path: &str, fields: &str) -> Load<Vec<T>>
where
    T: DeserializeOwned + Send + 'static,
{
    let query: &[(&str, &str)] = if fields.is_empty() {
        &[]
    } else {
        &[("fields", fields)]
    };
    api.get(format!("{GEO}/{path}"), query)
}

/// Shows the progress of one download, and restarts it on demand if it failed.
fn progress<T>(
    ui: &mut egui::Ui,
    label: &str,
    load: &mut Load<T>,
    retry: impl FnOnce() -> Load<T>,
) {
    load.poll();
    let mut restart = false;
    ui.horizontal(|ui| match load {
        Load::Loading(_) => {
            ui.spinner();
            ui.label(label);
        }
        Load::Ready(_) => {
            ui.label(format!("✔ {label}"));
        }
        Load::Failed(error) => {
            ui.colored_label(Color32::RED, format!("{label} : {error}"));
            restart = ui.button("Réessayer").clicked();
        }
    });
    if restart {
        *load = retry();
    }
}

impl Loading {
    fn communes(api: &Api) -> Load<Vec<Commune>> {
        fetch_list(
            api,
            "communes",
            "nom,code,codesPostaux,codeDepartement,codeRegion,population,siren,codeEpci,surface,centre",
        )
    }

    fn deleguees(api: &Api) -> Load<Vec<Deleguee>> {
        fetch_list(
            api,
            "communes_associees_deleguees",
            "nom,code,type,chefLieu,codeDepartement,codeRegion,codeEpci,surface,centre",
        )
    }

    fn new(api: &Api) -> Self {
        Self {
            communes: Self::communes(api),
            deleguees: Self::deleguees(api),
            departements: fetch_list(api, "departements", ""),
            regions: fetch_list(api, "regions", ""),
            epcis: fetch_list(api, "epcis", ""),
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, api: &Api) {
        ui.heading("Chargement des données de geo.api.gouv.fr");
        progress(ui, "Communes", &mut self.communes, || Self::communes(api));
        progress(ui, "Communes déléguées", &mut self.deleguees, || {
            Self::deleguees(api)
        });
        progress(ui, "Départements", &mut self.departements, || {
            fetch_list(api, "departements", "")
        });
        progress(ui, "Régions", &mut self.regions, || {
            fetch_list(api, "regions", "")
        });
        progress(ui, "Intercommunalités", &mut self.epcis, || {
            fetch_list(api, "epcis", "")
        });
    }

    /// Builds the store once everything has arrived.
    fn take(&mut self) -> Option<Store> {
        fn take<T>(load: &mut Load<Vec<T>>) -> Vec<T> {
            match load {
                Load::Ready(items) => std::mem::take(items),
                _ => Vec::new(),
            }
        }
        let complete = self.communes.ready().is_some()
            && self.deleguees.ready().is_some()
            && self.departements.ready().is_some()
            && self.regions.ready().is_some()
            && self.epcis.ready().is_some();
        complete.then(|| {
            Store::new(
                take(&mut self.communes),
                take(&mut self.deleguees),
                take(&mut self.departements),
                take(&mut self.regions),
                take(&mut self.epcis),
            )
        })
    }
}

struct Explorer {
    store: Store,
    tab: Tab,
    communes: CommunesTab,
    deleguees: DelegueesTab,
    departements: DepartementsTab,
    regions: RegionsTab,
    epcis: EpcisTab,
    stats: Stats,
    adresses: AdressesTab,
    detail: Option<DetailPanel>,
    /// Map of the detail panel, created on first use and then kept for its tile cache.
    map: Option<MapView>,
}

impl Explorer {
    fn new(store: Store) -> Self {
        Self {
            stats: Stats::new(&store),
            store,
            tab: Tab::default(),
            communes: Default::default(),
            deleguees: Default::default(),
            departements: Default::default(),
            regions: Default::default(),
            epcis: Default::default(),
            adresses: Default::default(),
            detail: None,
            map: None,
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, api: &Api) {
        egui::Panel::top("tabs").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (tab, label) in TABS {
                    ui.selectable_value(&mut self.tab, tab, label);
                }
            });
        });

        let mut action = None;
        if self.tab != Tab::Adresses
            && let Some(detail) = &mut self.detail
        {
            let map = self.map.get_or_insert_with(|| MapView::new(ui.ctx()));
            let (detail_action, close) = egui::Panel::right("detail")
                .resizable(true)
                .default_size(380.0)
                .show(ui, |ui| detail.ui(ui, api, &self.store, map))
                .inner;
            action = detail_action;
            if close {
                self.detail = None;
            }
        }

        let selection = self.detail.as_ref().map(DetailPanel::selection);
        let tab_action = egui::CentralPanel::default()
            .show(ui, |ui| {
                let store = &self.store;
                match self.tab {
                    Tab::Communes => self.communes.ui(ui, store, selection),
                    Tab::Deleguees => self.deleguees.ui(ui, store, selection),
                    Tab::Departements => self.departements.ui(ui, store),
                    Tab::Regions => self.regions.ui(ui, store),
                    Tab::Epcis => self.epcis.ui(ui, store),
                    Tab::Stats => self.stats.ui(ui, store),
                    Tab::Adresses => {
                        self.adresses.ui(ui, api, store);
                        None
                    }
                }
            })
            .inner;

        if let Some(action) = action.or(tab_action) {
            self.apply(ui.ctx(), api, action);
        }
    }

    fn apply(&mut self, ctx: &egui::Context, api: &Api, action: Action) {
        match action {
            Action::Select(selection) => self.select(ctx, api, selection),
            Action::ShowCommunes(scope) => {
                self.communes.restrict(scope);
                self.tab = Tab::Communes;
            }
            Action::SearchAddresses(commune) => {
                self.adresses.restrict(commune);
                self.tab = Tab::Adresses;
            }
        }
        ctx.request_repaint();
    }

    fn select(&mut self, ctx: &egui::Context, api: &Api, selection: Selection) {
        let map = self.map.get_or_insert_with(|| MapView::new(ctx));
        self.detail = Some(DetailPanel::new(api, &self.store, selection, map));
    }
}

enum State {
    Loading(Box<Loading>),
    Ready(Box<Explorer>),
}

pub struct BanExplorer {
    api: Api,
    state: State,
}

impl BanExplorer {
    pub fn new(ctx: &egui::Context) -> Self {
        let api = Api::new(ctx);
        let state = State::Loading(Box::new(Loading::new(&api)));
        Self { api, state }
    }
}

impl eframe::App for BanExplorer {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        match &mut self.state {
            State::Loading(loading) => {
                egui::CentralPanel::default().show(ui, |ui| loading.ui(ui, &self.api));
                if let Some(store) = loading.take() {
                    self.state = State::Ready(Box::new(Explorer::new(store)));
                    ui.request_repaint();
                }
            }
            State::Ready(explorer) => explorer.ui(ui, &self.api),
        }
    }
}
