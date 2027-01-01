//! HTTP requests. Each request runs in the background and hands its result back to the UI
//! through a channel.

use std::sync::mpsc;

use serde::de::DeserializeOwned;

pub const GEO: &str = "https://geo.api.gouv.fr";
pub const GEOCODAGE: &str = "https://data.geopf.fr/geocodage";

#[derive(Clone)]
pub struct Api {
    client: reqwest::Client,
    ctx: egui::Context,
}

impl Api {
    pub fn new(ctx: &egui::Context) -> Self {
        let builder = reqwest::Client::builder();
        #[cfg(not(target_arch = "wasm32"))]
        let builder = builder
            .user_agent("ban-explorer")
            .timeout(std::time::Duration::from_secs(60));

        Self {
            client: builder.build().unwrap_or_default(),
            ctx: ctx.clone(),
        }
    }

    pub fn get<T>(&self, url: String, query: &[(&str, &str)]) -> Load<T>
    where
        T: DeserializeOwned + Send + 'static,
    {
        let (sender, receiver) = mpsc::channel();
        let request = self.client.get(url).query(query);
        let ctx = self.ctx.clone();
        spawn(async move {
            let result = async { request.send().await?.error_for_status()?.json::<T>().await };
            // The receiver is gone when the UI is no longer interested in the answer.
            let _ = sender.send(result.await.map_err(|error| error.to_string()));
            ctx.request_repaint();
        });
        Load::Loading(receiver)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn(future: impl Future<Output = ()> + Send + 'static) {
    tokio::spawn(future);
}

#[cfg(target_arch = "wasm32")]
fn spawn(future: impl Future<Output = ()> + 'static) {
    wasm_bindgen_futures::spawn_local(future);
}

/// State of a value fetched from the network.
pub enum Load<T> {
    Loading(mpsc::Receiver<Result<T, String>>),
    Ready(T),
    Failed(String),
}

impl<T> Load<T> {
    /// Picks up the answer if it has arrived.
    pub fn poll(&mut self) {
        let Load::Loading(receiver) = self else {
            return;
        };
        match receiver.try_recv() {
            Ok(Ok(value)) => *self = Load::Ready(value),
            Ok(Err(error)) => *self = Load::Failed(error),
            Err(mpsc::TryRecvError::Disconnected) => {
                *self = Load::Failed("requête interrompue".to_owned());
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    pub fn ready(&self) -> Option<&T> {
        match self {
            Load::Ready(value) => Some(value),
            _ => None,
        }
    }
}
