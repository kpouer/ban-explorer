mod api;
mod app;
mod filter;
mod model;
mod store;
mod ui;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    // reqwest and walkers need a tokio runtime, kept alive for the whole application.
    let runtime = tokio::runtime::Runtime::new()?;
    let _guard = runtime.enter();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1400.0, 900.0]),
        ..Default::default()
    };
    eframe::run_native(
        "BAN Explorer",
        options,
        Box::new(|cc| Ok(Box::new(app::BanExplorer::new(&cc.egui_ctx)))),
    )?;
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use web_sys::wasm_bindgen::JsCast as _;

    console_error_panic_hook::set_once();
    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window()
            .and_then(|window| window.document())
            .expect("no document");
        let canvas = document
            .get_element_by_id("app")
            .and_then(|element| element.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .expect("no canvas #app");

        let started = eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(|cc| Ok(Box::new(app::BanExplorer::new(&cc.egui_ctx)))),
            )
            .await;

        if let Some(loading) = document.get_element_by_id("loading") {
            match started {
                Ok(()) => loading.remove(),
                Err(error) => {
                    loading.set_text_content(Some(&format!("Échec du démarrage : {error:?}")))
                }
            }
        }
    });
}
