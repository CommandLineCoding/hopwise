//! WebAssembly entry point. The app runs this inside a Web Worker and talks to
//! it with JSON strings, so no engine types cross the boundary.

use hopwise_engine::Network;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Sim {
    network: Network,
}

#[wasm_bindgen]
impl Sim {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Sim {
        Sim {
            network: Network::new(),
        }
    }

    /// Runs one command, given as JSON, and returns the reply as JSON.
    pub fn command(&mut self, json: &str) -> String {
        self.network.apply_json(json)
    }

    /// Moves time forward and returns what happened, as JSON.
    pub fn advance(&mut self, real_ms: f64, slow: f64) -> String {
        self.network.advance_json(real_ms, slow)
    }

    /// Returns what happened since the last update without moving time.
    pub fn update(&mut self) -> String {
        self.network.update_json()
    }
}

impl Default for Sim {
    fn default() -> Self {
        Self::new()
    }
}
