# BAN Explorer

Explorateur des communes françaises et de la Base Adresse Nationale, écrit avec
[egui](https://github.com/emilk/egui), pour le web (wasm32) et le bureau.

## Lancement

```sh
cargo run --release        # application native
trunk serve --release      # web, sur http://127.0.0.1:8080
trunk build --release      # fichiers à déployer, dans dist/
```

Le web demande la cible `wasm32-unknown-unknown` et [trunk](https://trunkrs.dev).

## Publication

Chaque push sur `main` teste, compile en wasm32 et publie le site sur GitHub Pages
(`.github/workflows/pages.yml`). À activer une fois dans le dépôt : *Settings → Pages →
Source : GitHub Actions*.

## Fonctionnalités

- Tables filtrables et triables : communes, communes déléguées et associées, départements,
  régions, intercommunalités.
- La recherche ignore les accents, la casse, les tirets et les apostrophes.
- Fiche d'une commune avec carte et contour.
- Statistiques.
- Recherche d'adresses et géocodage inverse (clic sur la carte).

## Sources

- [API Découpage administratif](https://geo.api.gouv.fr) : communes, départements, régions, EPCI.
- [Service de géocodage de la Géoplateforme](https://data.geopf.fr/geocodage) : adresses de la BAN.
- Fond de carte : [© les contributeurs d'OpenStreetMap](https://www.openstreetmap.org/copyright).
  Les [conditions d'usage des tuiles](https://operations.osmfoundation.org/policies/tiles/)
  interdisent un trafic important.
