// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The plugin that connects MXL DOMAIN EXPLORER to the Tap host: GET /api/mxl/explorer and
//! GET /api/mxl/explorer/flow, and its device (the flows that its meters read).
//!
//! Why a separate file: the host contract (wbs_plugin) is one job, apart from the explorer (lib.rs). The host calls
//! `plug` once.

use wbs_plugin::reply::json_error;
use wbs_plugin::{json_reply, Plugin, RouteResult};

/// The explorer plugin for the host. Why: the host sends each GET on its two paths to this plugin.
struct ExplorerPlugin;

impl Plugin for ExplorerPlugin {
    wbs_plugin::endpoints!();
    /// Gives the plugin's name. Why: the host lists and logs the plugin by this name.
    fn name(&self) -> &'static str {
        "mxl-explorer"
    }
    /// Gives one device: the explorer, on while a meter runs, reading the metered flows.
    ///
    /// Why: GET /api/plugins and the BCP-008 status list what each module reads.
    fn devices(&self) -> Vec<wbs_plugin::Device> {
        let reads = crate::metered();
        vec![wbs_plugin::Device {
            id: "explorer".into(),
            label: "MXL EXPLORER".into(),
            kind: "analyzer".into(),
            on: !reads.is_empty(),
            writes: vec![],
            reads,
            endpoints: vec!["/api/mxl/explorer".into(), "/api/mxl/explorer/flow".into()],
            extra: serde_json::Value::Null,
        }]
    }
    /// Answers the two GETs. Why: the face polls them; a GET only reads (the meters start and stop by themselves).
    fn get(&self, path: &str, query: &str) -> Option<RouteResult> {
        match path {
            "/api/mxl/explorer" => Some(Ok(json_reply(&crate::explorer(query)))),
            "/api/mxl/explorer/flow" => Some(Ok(match crate::flow(query) {
                Ok(v) => json_reply(&v),
                Err(e) => json_error(404, &e),
            })),
            _ => None,
        }
    }
}

/// Plugs MXL DOMAIN EXPLORER into the host. Why: the host's build step calls each plugin's `plug`.
pub fn plug() {
    wbs_plugin::register(&ExplorerPlugin);
}
