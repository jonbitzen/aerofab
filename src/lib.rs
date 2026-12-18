//! aerofab: a SolidCraft plugin for model aircraft parts, built on airfoilgeo.
//!
//! The plugin is a WebAssembly component for SolidCraft's world `command-plugin`
//! (`wit/plugin.wit`). Its entries are in `plugin/plugin.json`; each one is plain Rust in its
//! own module, written against the [`profile::Host`] trait so it is tested natively.

pub mod profile;

#[cfg(target_arch = "wasm32")]
mod component {
    use crate::profile::{self, Host, ProfileError};
    use serde_json::Value;

    wit_bindgen::generate!({
        world: "command-plugin",
        path: "wit",
    });

    use craft::plugin::types::{CommandFailure, FieldFailure, PluginError};
    use craft::plugin::{commands, files};

    fn describe(error: PluginError) -> String {
        match error {
            PluginError::PermissionDenied(s)
            | PluginError::LimitExceeded(s)
            | PluginError::Trap(s)
            | PluginError::Unsupported(s) => s,
            PluginError::CommandFailed(f) => format!("{}: {}", f.command, f.reason),
            PluginError::InvalidManifest(f) | PluginError::InvalidInput(f) => {
                format!("{}: {}", f.field, f.reason)
            }
            PluginError::Cancelled => "cancelled".into(),
        }
    }

    struct SolidCraft;

    impl Host for SolidCraft {
        fn run(&mut self, command: &str, args: Value) -> Result<Value, String> {
            let reply = commands::run(command, &args.to_string()).map_err(describe)?;
            serde_json::from_str(&reply).map_err(|e| format!("unreadable reply: {e}"))
        }

        fn read_file(&mut self, grant: &str, path: &str) -> Result<Vec<u8>, String> {
            files::read_file(grant, path).map_err(describe)
        }
    }

    struct Component;

    impl exports::craft::plugin::entry::Guest for Component {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            let invalid = |field: &str, reason: String| {
                PluginError::InvalidInput(FieldFailure {
                    field: field.into(),
                    reason,
                })
            };
            match entry.as_str() {
                "airfoil-profile" => {
                    let params: profile::Params = serde_json::from_str(&params)
                        .map_err(|e| invalid("params", e.to_string()))?;
                    match profile::draw(&params, &mut SolidCraft) {
                        Ok(reply) => Ok(reply.to_string()),
                        Err(ProfileError::InvalidInput(field, reason)) => {
                            Err(invalid(&format!("params.{field}"), reason))
                        }
                        Err(ProfileError::Unsupported(reason)) => {
                            Err(PluginError::Unsupported(reason))
                        }
                        Err(ProfileError::CommandFailed(command, reason)) => {
                            Err(PluginError::CommandFailed(CommandFailure {
                                command,
                                reason,
                            }))
                        }
                    }
                }
                other => Err(PluginError::Unsupported(format!("no entry named {other}"))),
            }
        }
    }

    export!(Component);
}
