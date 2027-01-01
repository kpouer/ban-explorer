//! OpenStreetMap widget with markers and outlines.

use egui::{Align2, Color32, FontId, Pos2, Stroke, pos2, vec2};
use walkers::sources::{OpenStreetMap, TileUrls as _};
use walkers::{
    HeaderValue, HttpOptions, HttpTiles, Map, MapMemory, Plugin, Position, Projector, lon_lat,
};

const FRANCE: [f64; 2] = [2.4, 46.6];

pub struct Marker<'a> {
    /// Longitude, latitude.
    pub position: [f64; 2],
    pub color: Color32,
    pub label: &'a str,
}

struct Overlay<'a> {
    markers: &'a [Marker<'a>],
    rings: &'a [&'a [[f64; 2]]],
}

fn screen(projector: &Projector, [lon, lat]: [f64; 2]) -> Pos2 {
    projector.project(lon_lat(lon, lat)).to_pos2()
}

impl Plugin for Overlay<'_> {
    fn run(
        self: Box<Self>,
        ui: &mut egui::Ui,
        response: &egui::Response,
        projector: &Projector,
        _map_memory: &MapMemory,
    ) {
        let painter = ui.painter().with_clip_rect(response.rect);
        let outline = Stroke::new(2.0, Color32::from_rgb(200, 30, 60));
        for ring in self.rings {
            let points = ring.iter().map(|&p| screen(projector, p)).collect();
            painter.add(egui::Shape::line(points, outline));
        }
        for marker in self.markers {
            let center = screen(projector, marker.position);
            painter.circle(center, 6.0, marker.color, Stroke::new(2.0, Color32::WHITE));
            let hovered = response
                .hover_pos()
                .is_some_and(|p| p.distance(center) < 10.0);
            if hovered {
                let galley = painter.layout_no_wrap(
                    marker.label.to_owned(),
                    FontId::proportional(13.0),
                    Color32::BLACK,
                );
                let rect =
                    Align2::CENTER_BOTTOM.anchor_size(center - vec2(0.0, 10.0), galley.size());
                painter.rect_filled(rect.expand(3.0), 3.0, Color32::WHITE);
                painter.galley(rect.min, galley, Color32::BLACK);
            }
        }
    }
}

pub struct MapView {
    tiles: HttpTiles,
    memory: MapMemory,
    /// Bounding box to show at the next frame: min then max, longitude and latitude.
    fit: Option<([f64; 2], [f64; 2])>,
}

impl MapView {
    pub fn new(ctx: &egui::Context) -> Self {
        // The browser sets its own user agent.
        let options = HttpOptions {
            user_agent: (!cfg!(target_arch = "wasm32"))
                .then(|| HeaderValue::from_static("ban-explorer")),
            ..Default::default()
        };
        let mut memory = MapMemory::default();
        // Only fails for out of range zoom levels.
        let _ = memory.set_zoom(5.0);
        Self {
            tiles: HttpTiles::with_options(OpenStreetMap, options, ctx.clone()),
            memory,
            fit: None,
        }
    }

    /// Centers and zooms the map so that all the points are visible.
    pub fn fit(&mut self, points: impl IntoIterator<Item = [f64; 2]>) {
        self.fit = points.into_iter().fold(None, |bounds, [x, y]| {
            let (min, max) = bounds.unwrap_or(([x, y], [x, y]));
            Some((
                [min[0].min(x), min[1].min(y)],
                [max[0].max(x), max[1].max(y)],
            ))
        });
    }

    /// Shows the map and returns the longitude and latitude of a click.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        markers: &[Marker],
        rings: &[&[[f64; 2]]],
    ) -> Option<[f64; 2]> {
        let size = ui.available_size();
        if let Some((min, max)) = self.fit.take() {
            let center = lon_lat((min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0);
            self.memory.center_at(center);
            let _ = self.memory.set_zoom(zoom_for(min, max, size));
        }

        let home: Position = lon_lat(FRANCE[0], FRANCE[1]);
        let response = Map::new(Some(&mut self.tiles), &mut self.memory, home)
            .with_plugin(Overlay { markers, rings })
            .zoom_with_ctrl(false)
            .show(ui, |_, response, projector, _| {
                response
                    .clicked()
                    .then(|| response.interact_pointer_pos())
                    .flatten()
                    .map(|p| projector.unproject(p.to_vec2()))
            });

        attribution(ui, response.response.rect);
        response.inner.map(|p| [p.x(), p.y()])
    }
}

/// Required by the OpenStreetMap tile usage policy.
fn attribution(ui: &mut egui::Ui, map: egui::Rect) {
    let source = OpenStreetMap.attribution();
    let rect = egui::Rect::from_min_max(pos2(map.left(), map.bottom() - 18.0), map.max);
    ui.painter()
        .rect_filled(rect, 0.0, Color32::from_white_alpha(200));
    ui.put(
        rect,
        egui::Hyperlink::from_label_and_url(
            egui::RichText::new(format!("© {}", source.text))
                .small()
                .color(Color32::BLACK),
            source.url,
        )
        .open_in_new_tab(true),
    );
}

/// Web Mercator zoom level at which the box fills most of a view of the given size.
fn zoom_for(min: [f64; 2], max: [f64; 2], size: egui::Vec2) -> f64 {
    let mercator = |lat: f64| lat.to_radians().tan().asinh() / std::f64::consts::TAU;
    let width = ((max[0] - min[0]) / 360.0).max(1e-9);
    let height = (mercator(max[1]) - mercator(min[1])).max(1e-9);
    let zoom_x = (f64::from(size.x) / 256.0 / width).log2();
    let zoom_y = (f64::from(size.y) / 256.0 / height).log2();
    (zoom_x.min(zoom_y) - 0.2).clamp(1.0, 16.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_follows_the_box_size() {
        let view = vec2(512.0, 512.0);
        let world = zoom_for([-180.0, -85.0], [180.0, 85.0], view);
        assert!((0.9..1.1).contains(&world), "{world}");
        let town = zoom_for([5.0, 45.0], [5.05, 45.05], view);
        assert!((11.0..15.0).contains(&town), "{town}");
        assert_eq!(zoom_for([5.0, 45.0], [5.0, 45.0], view), 16.0);
    }
}
