//! All the reference data, indexed and joined.

use std::collections::{BTreeMap, HashMap};

use crate::filter::normalize;
use crate::model::{Commune, Deleguee, Departement, Epci, Region};

/// An item with the normalized form of its name, used by filters and sorting.
pub struct Named<T> {
    pub item: T,
    pub key: String,
}

/// Totals over the communes of a département, region or EPCI.
#[derive(Default, Clone, Copy)]
pub struct Totals {
    pub communes: u64,
    pub population: u64,
    /// Hectares.
    pub surface: f64,
}

impl Totals {
    fn add(&mut self, commune: &Commune) {
        self.communes += 1;
        self.population += commune.population.unwrap_or(0);
        self.surface += commune.surface.unwrap_or(0.0);
    }
}

pub struct Store {
    pub communes: Vec<Named<Commune>>,
    pub deleguees: Vec<Named<Deleguee>>,
    pub departements: Vec<Named<Departement>>,
    pub regions: Vec<Named<Region>>,
    pub epcis: Vec<Named<Epci>>,
    commune_index: HashMap<String, usize>,
    deleguees_by_chef_lieu: HashMap<String, Vec<usize>>,
    departement_names: HashMap<String, String>,
    region_names: HashMap<String, String>,
    epci_names: HashMap<String, String>,
    departement_totals: HashMap<String, Totals>,
    region_totals: HashMap<String, Totals>,
    epci_totals: HashMap<String, Totals>,
}

/// Overseas collectivities, which the départements endpoint does not list.
const COLLECTIVITES: [(&str, &str); 8] = [
    ("975", "Saint-Pierre-et-Miquelon"),
    ("977", "Saint-Barthélemy"),
    ("978", "Saint-Martin"),
    ("984", "Terres australes et antarctiques françaises"),
    ("986", "Wallis-et-Futuna"),
    ("987", "Polynésie française"),
    ("988", "Nouvelle-Calédonie"),
    ("989", "Île de Clipperton"),
];

fn named<T>(items: Vec<T>, name: impl Fn(&T) -> &str) -> Vec<Named<T>> {
    items
        .into_iter()
        .map(|item| Named {
            key: normalize(name(&item)),
            item,
        })
        .collect()
}

impl Store {
    pub fn new(
        communes: Vec<Commune>,
        deleguees: Vec<Deleguee>,
        departements: Vec<Departement>,
        regions: Vec<Region>,
        epcis: Vec<Epci>,
    ) -> Self {
        let mut commune_index = HashMap::new();
        let mut departement_totals: HashMap<String, Totals> = HashMap::new();
        let mut region_totals: HashMap<String, Totals> = HashMap::new();
        let mut epci_totals: HashMap<String, Totals> = HashMap::new();
        for (index, commune) in communes.iter().enumerate() {
            commune_index.insert(commune.code.clone(), index);
            departement_totals
                .entry(commune.code_departement.clone())
                .or_default()
                .add(commune);
            region_totals
                .entry(commune.code_region.clone())
                .or_default()
                .add(commune);
            if let Some(code) = &commune.code_epci {
                epci_totals.entry(code.clone()).or_default().add(commune);
            }
        }

        let mut deleguees_by_chef_lieu: HashMap<String, Vec<usize>> = HashMap::new();
        for (index, deleguee) in deleguees.iter().enumerate() {
            deleguees_by_chef_lieu
                .entry(deleguee.chef_lieu.clone())
                .or_default()
                .push(index);
        }

        let departement_names = COLLECTIVITES
            .iter()
            .map(|(code, nom)| ((*code).to_owned(), (*nom).to_owned()))
            .chain(departements.iter().map(|d| (d.code.clone(), d.nom.clone())))
            .collect();
        let region_names = regions
            .iter()
            .map(|r| (r.code.clone(), r.nom.clone()))
            .collect();
        let epci_names = epcis
            .iter()
            .map(|e| (e.code.clone(), e.nom.clone()))
            .collect();

        Self {
            communes: named(communes, |c| &c.nom),
            deleguees: named(deleguees, |d| &d.nom),
            departements: named(departements, |d| &d.nom),
            regions: named(regions, |r| &r.nom),
            epcis: named(epcis, |e| &e.nom),
            commune_index,
            deleguees_by_chef_lieu,
            departement_names,
            region_names,
            epci_names,
            departement_totals,
            region_totals,
            epci_totals,
        }
    }

    pub fn commune_index(&self, code: &str) -> Option<usize> {
        self.commune_index.get(code).copied()
    }

    pub fn commune_name<'a>(&'a self, code: &'a str) -> &'a str {
        self.commune_index(code)
            .map_or(code, |index| &self.communes[index].item.nom)
    }

    pub fn departement_name<'a>(&'a self, code: &'a str) -> &'a str {
        self.departement_names
            .get(code)
            .map_or(code, String::as_str)
    }

    pub fn region_name<'a>(&'a self, code: &'a str) -> &'a str {
        self.region_names.get(code).map_or(code, String::as_str)
    }

    pub fn epci_name<'a>(&'a self, code: &'a str) -> &'a str {
        self.epci_names.get(code).map_or(code, String::as_str)
    }

    pub fn departement_totals(&self, code: &str) -> Totals {
        self.departement_totals
            .get(code)
            .copied()
            .unwrap_or_default()
    }

    pub fn region_totals(&self, code: &str) -> Totals {
        self.region_totals.get(code).copied().unwrap_or_default()
    }

    pub fn epci_totals(&self, code: &str) -> Totals {
        self.epci_totals.get(code).copied().unwrap_or_default()
    }

    pub fn deleguees_of(&self, code: &str) -> &[usize] {
        self.deleguees_by_chef_lieu
            .get(code)
            .map_or(&[], Vec::as_slice)
    }

    /// Every département code in use, including overseas collectivities, sorted.
    pub fn departement_codes(&self) -> Vec<(&str, &str)> {
        let mut codes: Vec<_> = self
            .departement_totals
            .keys()
            .map(|code| (code.as_str(), self.departement_name(code)))
            .collect();
        codes.sort_unstable();
        codes
    }

    /// The most frequent commune names, with their number of occurrences.
    pub fn homonyms(&self, limit: usize) -> Vec<(&str, usize)> {
        let mut counts: BTreeMap<&str, (&str, usize)> = BTreeMap::new();
        for commune in &self.communes {
            counts
                .entry(&commune.key)
                .or_insert((&commune.item.nom, 0))
                .1 += 1;
        }
        let mut names: Vec<_> = counts.into_values().filter(|(_, n)| *n > 1).collect();
        names.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        names.truncate(limit);
        names
    }
}

/// Inhabitants per km².
pub fn density(population: u64, surface_hectares: f64) -> Option<f64> {
    (surface_hectares > 0.0).then_some(population as f64 / (surface_hectares / 100.0))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn sample() -> Store {
        let communes = serde_json::from_str(
            r#"[
            {"nom":"Saint-Denis","code":"93066","codeDepartement":"93","codeRegion":"11","population":100,"surface":200,"codeEpci":"E1"},
            {"nom":"Saint-Denis","code":"97411","codeDepartement":"974","codeRegion":"04","population":300,"surface":100},
            {"nom":"Papeete","code":"98735","codeDepartement":"987"}]"#,
        )
        .unwrap();
        let deleguees = serde_json::from_str(
            r#"[{"nom":"Ancienne","code":"93001","type":"commune-deleguee","chefLieu":"93066"}]"#,
        )
        .unwrap();
        let departements =
            serde_json::from_str(r#"[{"nom":"Seine-Saint-Denis","code":"93","codeRegion":"11"}]"#)
                .unwrap();
        let regions = serde_json::from_str(r#"[{"nom":"Île-de-France","code":"11"}]"#).unwrap();
        Store::new(communes, deleguees, departements, regions, Vec::new())
    }

    #[test]
    fn joins_and_totals() {
        let store = sample();
        assert_eq!(store.commune_name("93066"), "Saint-Denis");
        assert_eq!(store.commune_name("00000"), "00000");
        assert_eq!(store.departement_name("987"), "Polynésie française");
        assert_eq!(store.departement_totals("93").population, 100);
        assert_eq!(store.epci_totals("E1").communes, 1);
        assert_eq!(store.deleguees_of("93066"), [0]);
        assert_eq!(store.homonyms(5), [("Saint-Denis", 2)]);
        assert_eq!(density(100, 200.0), Some(50.0));
        assert_eq!(density(100, 0.0), None);
    }
}
