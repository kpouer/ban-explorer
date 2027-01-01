//! JSON documents returned by the APIs.

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Point {
    /// Longitude, latitude.
    pub coordinates: [f64; 2],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Commune {
    pub nom: String,
    pub code: String,
    #[serde(default)]
    pub codes_postaux: Vec<String>,
    #[serde(default)]
    pub code_departement: String,
    #[serde(default)]
    pub code_region: String,
    pub population: Option<u64>,
    pub siren: Option<String>,
    pub code_epci: Option<String>,
    /// Hectares.
    pub surface: Option<f64>,
    pub centre: Option<Point>,
}

/// A "commune associée" or "commune déléguée".
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Deleguee {
    pub nom: String,
    pub code: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub chef_lieu: String,
    #[serde(default)]
    pub code_departement: String,
    #[serde(default)]
    pub code_region: String,
    pub code_epci: Option<String>,
    /// Hectares.
    pub surface: Option<f64>,
    pub centre: Option<Point>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Departement {
    pub nom: String,
    pub code: String,
    #[serde(default)]
    pub code_region: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Region {
    pub nom: String,
    pub code: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Epci {
    pub nom: String,
    pub code: String,
    #[serde(default)]
    pub codes_departements: Vec<String>,
    pub population: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", content = "coordinates")]
pub enum Geometry {
    Polygon(Vec<Vec<[f64; 2]>>),
    MultiPolygon(Vec<Vec<Vec<[f64; 2]>>>),
}

impl Geometry {
    /// All the rings, outer boundaries and holes alike.
    pub fn rings(&self) -> Vec<&[[f64; 2]]> {
        match self {
            Geometry::Polygon(polygon) => polygon.iter().map(Vec::as_slice).collect(),
            Geometry::MultiPolygon(polygons) => {
                polygons.iter().flatten().map(Vec::as_slice).collect()
            }
        }
    }
}

/// Extra information fetched when a commune is selected.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    pub mairie: Option<Point>,
    pub contour: Option<Geometry>,
    #[serde(default)]
    pub anciens_codes: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct FeatureCollection {
    pub features: Vec<Feature>,
}

#[derive(Debug, Deserialize)]
pub struct Feature {
    pub geometry: Point,
    pub properties: Address,
}

#[derive(Debug, Deserialize)]
pub struct Address {
    pub label: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    pub score: Option<f64>,
    #[serde(default)]
    pub postcode: String,
    #[serde(default)]
    pub citycode: String,
    #[serde(default)]
    pub city: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commune_with_missing_fields() {
        let commune: Commune = serde_json::from_str(r#"{"nom":"X","code":"98701"}"#).unwrap();
        assert_eq!(commune.population, None);
        assert!(commune.codes_postaux.is_empty());
    }

    #[test]
    fn deleguee() {
        let deleguee: Deleguee = serde_json::from_str(
            r#"{"nom":"Cordieux","code":"01120","type":"commune-associee","chefLieu":"01262",
                "centre":{"type":"Point","coordinates":[5.02,45.91]},"surface":1118.12}"#,
        )
        .unwrap();
        assert_eq!(deleguee.chef_lieu, "01262");
        assert_eq!(deleguee.kind, "commune-associee");
    }

    #[test]
    fn detail_with_multipolygon() {
        let detail: Detail = serde_json::from_str(
            r#"{"contour":{"type":"MultiPolygon","coordinates":[[[[0,0],[1,0],[0,0]]],[[[2,2],[3,2],[2,2]]]]}}"#,
        )
        .unwrap();
        assert_eq!(detail.contour.unwrap().rings().len(), 2);
    }
}
