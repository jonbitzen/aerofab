//! The "Airfoil profile" command: builds an airfoil with airfoilgeo and draws it in a new
//! SolidCraft sketch as one fitted spline, closed by a line across a blunt trailing edge.
//!
//! Everything here is plain Rust behind the [`Host`] trait, so it is tested natively with a fake
//! host; `lib.rs` connects it to SolidCraft's plugin interface.

use airfoilgeo::{Airfoil, Spacing, TrailingEdgeBlend};
use serde::Deserialize;
use serde_json::{Value, json};

/// The install-time read grant for airfoil coordinate files.
pub const AIRFOIL_FOLDER: &str = "airfoils";

/// What the plugin needs from SolidCraft.
pub trait Host {
    /// Runs one SolidCraft command and returns its JSON reply, or a message saying why it failed.
    fn run(&mut self, command: &str, args: Value) -> Result<Value, String>;
    /// Reads a whole file from a folder the user granted, `path` relative to that folder.
    fn read_file(&mut self, grant: &str, path: &str) -> Result<Vec<u8>, String>;
}

/// Where the airfoil comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// A NACA 4-digit designation.
    Naca,
    /// A Selig or Lednicer `.dat` file in a granted folder.
    File,
}

/// How the trailing edge thickness is blended into the surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Blend {
    /// airfoilgeo's smootherstep blend over `blend_distance` of the chord.
    Smooth,
    /// AeroSandbox's linear blend over the whole chord.
    Linear,
}

/// The origin plane the sketch is drawn on. The airfoil's chord runs along the first axis and
/// its thickness along the second, so it is upright on each plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Plane {
    /// Chord along +X, thickness along +Y.
    XY,
    /// Chord along +X, thickness along +Z: a rib standing on the XY plane.
    XZ,
    /// Chord along +Y, thickness along +Z.
    YZ,
}

impl Plane {
    /// `(x_dir, y_dir, offset_dir)` in world coordinates. `offset_dir` is the positive world
    /// axis the plane is moved along, whichever way the sketch's normal faces (on XZ the normal
    /// is -Y, but a rib at station 40 belongs at Y = 40).
    fn axes(self) -> ([f64; 3], [f64; 3], [f64; 3]) {
        match self {
            Plane::XY => ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            Plane::XZ => ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            Plane::YZ => ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        }
    }
}

/// The entry's parameters, as SolidCraft passes them from the dialog (lengths in mm).
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Params {
    /// Where the airfoil comes from.
    pub source: Source,
    /// NACA 4-digit designation, such as "2412", for `Source::Naca`.
    pub naca: String,
    /// The `.dat` file, for `Source::File`: a path relative to the airfoil folder the user
    /// approved at install (the grant named [`AIRFOIL_FOLDER`]).
    pub file: String,
    /// Chord length in mm.
    pub chord: f64,
    /// Trailing edge thickness in mm (0 keeps the airfoil's own).
    pub trailing_edge_thickness: f64,
    /// How the thickness change is blended.
    pub blend: Blend,
    /// For `Blend::Smooth`: how far forward of the trailing edge the blend reaches, as a
    /// fraction of the chord, in (0, 1].
    pub blend_distance: f64,
    /// Points per surface after resampling (cosine spacing).
    pub points_per_side: u32,
    /// How far the fitted spline may stray from the resampled points, in mm.
    pub tolerance: f64,
    /// The plane the sketch is drawn on.
    pub plane: Plane,
    /// How far the sketch is moved off its origin plane, in mm, along +Z for XY, +Y for XZ and
    /// +X for YZ (for example a rib's spanwise station on the XZ plane).
    pub offset: f64,
    /// The new sketch's name.
    pub sketch_name: String,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            source: Source::Naca,
            naca: "2412".into(),
            file: String::new(),
            chord: 100.0,
            trailing_edge_thickness: 0.5,
            blend: Blend::Smooth,
            blend_distance: 0.25,
            points_per_side: 100,
            tolerance: 0.01,
            plane: Plane::XZ,
            offset: 0.0,
            sketch_name: "Airfoil".into(),
        }
    }
}

/// An error for the user, naming the parameter at fault when there is one.
#[derive(Debug, Clone, PartialEq)]
pub enum ProfileError {
    /// A parameter is wrong: `(field, reason)`.
    InvalidInput(String, String),
    /// A SolidCraft command failed: `(command, reason)`.
    CommandFailed(String, String),
    /// The input is fine, but this run cannot handle it; the text says why.
    Unsupported(String),
}

impl ProfileError {
    fn input(field: &str, reason: impl Into<String>) -> Self {
        ProfileError::InvalidInput(field.into(), reason.into())
    }
}

/// Builds the airfoil the parameters describe, in chord fractions (x from 0 to 1), before
/// scaling: loads or generates it, sets the trailing edge thickness and resamples it.
pub fn build_airfoil(params: &Params, host: &mut dyn Host) -> Result<Airfoil, ProfileError> {
    if !(params.chord.is_finite() && params.chord > 0.0) {
        return Err(ProfileError::input(
            "chord",
            "must be a length greater than 0 mm",
        ));
    }
    if params.points_per_side < 10 {
        return Err(ProfileError::input(
            "points_per_side",
            "must be at least 10",
        ));
    }
    let n = params.points_per_side as usize;

    let airfoil = match params.source {
        Source::Naca => Airfoil::naca4(params.naca.trim(), n)
            .map_err(|e| ProfileError::input("naca", e.to_string()))?,
        Source::File => {
            if params.file.trim().is_empty() {
                return Err(ProfileError::input(
                    "file",
                    "name the .dat file in the folder",
                ));
            }
            if is_full_path(params.file.trim()) {
                return Err(ProfileError::input(
                    "file",
                    format!(
                        "{} is a full path: give the file's name in the airfoil folder approved \
                         at install (Preferences > Plugins), such as goe174.dat",
                        params.file.trim()
                    ),
                ));
            }
            // SolidCraft 0.67's dialog preview runs without the plugin's folder grants, and a
            // refused read fails the whole run with "permission denied". Say what is going on
            // instead; Draw Profile reads the file.
            if is_preview(host) {
                return Err(ProfileError::Unsupported(
                    "the preview can't read airfoil files; click Draw Profile to draw it".into(),
                ));
            }
            let bytes = host
                .read_file(AIRFOIL_FOLDER, params.file.trim())
                .map_err(|e| {
                    ProfileError::input(
                        "file",
                        format!(
                            "{} could not be read from the airfoil folder ({e})",
                            params.file.trim()
                        ),
                    )
                })?;
            let text = String::from_utf8_lossy(&bytes);
            Airfoil::parse(&text)
                .map_err(|e| ProfileError::input("file", format!("{}: {e}", params.file.trim())))?
        }
    };

    let airfoil = if params.trailing_edge_thickness > 0.0 {
        let blend = match params.blend {
            Blend::Linear => TrailingEdgeBlend::Linear,
            Blend::Smooth => TrailingEdgeBlend::Smooth {
                distance: params.blend_distance,
            },
        };
        let thickness = params.trailing_edge_thickness / params.chord;
        airfoil
            .with_trailing_edge_thickness(thickness, blend)
            .map_err(|e| {
                let field = if params.blend == Blend::Smooth && e.to_string().contains("distance") {
                    "blend_distance"
                } else {
                    "trailing_edge_thickness"
                };
                ProfileError::input(field, e.to_string())
            })?
    } else if params.trailing_edge_thickness == 0.0 {
        airfoil
    } else {
        return Err(ProfileError::input(
            "trailing_edge_thickness",
            "must be 0 mm or more",
        ));
    };

    airfoil
        .without_duplicate_points()
        .and_then(|a| a.repanel(n, Spacing::Cosine))
        .map_err(|e| ProfileError::input("points_per_side", e.to_string()))
}

/// Whether this run is a dialog's live preview. A host that cannot answer is taken as a run
/// whose result is kept, so the read is tried.
fn is_preview(host: &mut dyn Host) -> bool {
    host.run("plugin.preview", json!({}))
        .ok()
        .and_then(|reply| reply.get("preview").and_then(Value::as_bool))
        .unwrap_or(false)
}

/// Whether `path` is absolute (Unix, Windows drive or UNC) or starts at the home folder, rather
/// than relative to the airfoil folder.
fn is_full_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    path.starts_with('/')
        || path.starts_with('\\')
        || path.starts_with('~')
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
}

/// The sketch-plane points of the profile in mm, Selig order (trailing edge, upper surface,
/// leading edge, lower surface, trailing edge).
pub fn sketch_points(airfoil: &Airfoil, chord: f64) -> Vec<[f64; 2]> {
    airfoil
        .coordinates()
        .iter()
        .map(|&[x, y]| [x * chord, y * chord])
        .collect()
}

/// Draws the profile: a new sketch, one spline through the points, a line closing a blunt
/// trailing edge, and the sketch finished. Returns a summary for the caller.
pub fn draw(params: &Params, host: &mut dyn Host) -> Result<Value, ProfileError> {
    if !(params.tolerance.is_finite() && (0.0001..=1.0).contains(&params.tolerance)) {
        return Err(ProfileError::input(
            "tolerance",
            "must be from 0.0001 to 1 mm",
        ));
    }
    let airfoil = build_airfoil(params, host)?;
    let points = sketch_points(&airfoil, params.chord);
    let gap = {
        let (a, b) = (points[0], points[points.len() - 1]);
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
    };

    let (x_dir, y_dir, offset_dir) = params.plane.axes();
    let origin = offset_dir.map(|n| n * params.offset);
    let name = if params.sketch_name.trim().is_empty() {
        "Airfoil"
    } else {
        params.sketch_name.trim()
    };

    let mut run = |command: &str, args: Value| {
        host.run(command, args)
            .map_err(|reason| ProfileError::CommandFailed(command.into(), reason))
    };

    run(
        "sketch.create",
        json!({"plane": {"origin": origin, "x_dir": x_dir, "y_dir": y_dir}, "name": name}),
    )?;
    let spline = run(
        "sketch.spline.fit_tolerance",
        json!({"points": points, "tolerance": params.tolerance}),
    )?;
    let curve = spline
        .get("curve")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            ProfileError::CommandFailed(
                "sketch.spline.fit_tolerance".into(),
                format!("its reply names no curve: {spline}"),
            )
        })?
        .to_string();
    // A blunt trailing edge needs a line to close the profile; a sharp one is already closed.
    if gap > 1e-6 {
        run(
            "sketch.line",
            json!({"points": [format!("{curve}.end"), format!("{curve}.start")]}),
        )?;
    }
    let solved = run("sketch.solve", json!({}))?;
    run("sketch.finish", json!({}))?;

    Ok(json!({
        "sketch": name,
        "airfoil": airfoil.name(),
        "chord_mm": params.chord,
        "trailing_edge_mm": gap,
        "max_thickness_mm": airfoil.max_thickness() * params.chord,
        "spline_points": spline.get("points"),
        "deviation_mm": spline.get("deviation"),
        "profiles": solved.get("profiles"),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Records each command and answers like SolidCraft does for the ones `draw` uses.
    #[derive(Default)]
    struct FakeHost {
        calls: Vec<(String, Value)>,
        file: Option<Vec<u8>>,
        preview: bool,
    }

    impl FakeHost {
        fn sketch_calls(&self) -> usize {
            self.calls
                .iter()
                .filter(|(c, _)| c.starts_with("sketch."))
                .count()
        }
    }

    impl Host for FakeHost {
        fn run(&mut self, command: &str, args: Value) -> Result<Value, String> {
            self.calls.push((command.into(), args));
            Ok(match command {
                "sketch.spline.fit_tolerance" => {
                    json!({"curve": "s1", "points": 30, "deviation": 0.004})
                }
                "sketch.solve" => json!({"profiles": 1}),
                "plugin.preview" => json!({"preview": self.preview}),
                _ => json!({}),
            })
        }
        fn read_file(&mut self, grant: &str, path: &str) -> Result<Vec<u8>, String> {
            assert_eq!(grant, AIRFOIL_FOLDER);
            self.file
                .clone()
                .ok_or_else(|| format!("{path}: no such file"))
        }
    }

    #[test]
    fn naca_profile_draws_spline_and_closing_line() {
        let mut host = FakeHost::default();
        let reply = draw(&Params::default(), &mut host).unwrap();
        let commands: Vec<&str> = host.calls.iter().map(|(c, _)| c.as_str()).collect();
        assert_eq!(
            commands,
            [
                "sketch.create",
                "sketch.spline.fit_tolerance",
                "sketch.line",
                "sketch.solve",
                "sketch.finish"
            ]
        );
        assert_eq!(host.calls[2].1["points"], json!(["s1.end", "s1.start"]));
        // 0.5 mm trailing edge on a 100 mm chord; NACA 2412 is 12 % thick.
        assert!((reply["trailing_edge_mm"].as_f64().unwrap() - 0.5).abs() < 1e-9);
        assert!((reply["max_thickness_mm"].as_f64().unwrap() - 12.0).abs() < 0.1);
        let points = host.calls[1].1["points"].as_array().unwrap().len();
        assert_eq!(points, 2 * 100 - 1);
    }

    #[test]
    fn sharp_trailing_edge_needs_no_line() {
        // A NACA 4-digit section has a small gap of its own (0.25 % of chord), so use a file
        // whose trailing edge is closed and keep it as it is.
        let mut host = FakeHost {
            file: Some(b"Sharp\n1 0\n0.5 0.06\n0 0\n0.5 -0.04\n1 0\n".to_vec()),
            ..FakeHost::default()
        };
        let params = Params {
            source: Source::File,
            file: "sharp.dat".into(),
            trailing_edge_thickness: 0.0,
            points_per_side: 20,
            ..Params::default()
        };
        draw(&params, &mut host).unwrap();
        assert!(host.calls.iter().all(|(c, _)| c != "sketch.line"));
    }

    #[test]
    fn xz_plane_is_upright_and_offset_along_plus_y() {
        let mut host = FakeHost::default();
        let params = Params {
            offset: 50.0,
            ..Params::default()
        };
        draw(&params, &mut host).unwrap();
        let plane = &host.calls[0].1["plane"];
        assert_eq!(plane["y_dir"], json!([0.0, 0.0, 1.0]));
        assert_eq!(plane["origin"], json!([0.0, 50.0, 0.0]));
    }

    #[test]
    fn reads_dat_file_through_the_airfoil_grant() {
        let mut host = FakeHost {
            file: Some(b"Test foil\n1 0\n0.5 0.06\n0 0\n0.5 -0.04\n1 0\n".to_vec()),
            ..FakeHost::default()
        };
        let params = Params {
            source: Source::File,
            file: "test.dat".into(),
            points_per_side: 20,
            ..Params::default()
        };
        let reply = draw(&params, &mut host).unwrap();
        assert_eq!(reply["airfoil"], "Test foil");
    }

    #[test]
    fn errors_name_the_field() {
        let mut host = FakeHost::default();
        let bad = |p: Params, host: &mut FakeHost| match draw(&p, host) {
            Err(ProfileError::InvalidInput(field, _)) => field,
            other => panic!("expected invalid input, got {other:?}"),
        };
        assert_eq!(
            bad(
                Params {
                    naca: "24x2".into(),
                    ..Params::default()
                },
                &mut host
            ),
            "naca"
        );
        assert_eq!(
            bad(
                Params {
                    chord: 0.0,
                    ..Params::default()
                },
                &mut host
            ),
            "chord"
        );
        assert_eq!(
            bad(
                Params {
                    source: Source::File,
                    ..Params::default()
                },
                &mut host
            ),
            "file"
        );
        assert_eq!(
            bad(
                Params {
                    source: Source::File,
                    file: "missing.dat".into(),
                    ..Params::default()
                },
                &mut host
            ),
            "file"
        );
        for full in [
            "/home/me/airfoils/goe174.dat",
            "C:\\airfoils\\goe174.dat",
            "~/goe174.dat",
        ] {
            let params = Params {
                source: Source::File,
                file: full.into(),
                ..Params::default()
            };
            match draw(&params, &mut host) {
                Err(ProfileError::InvalidInput(field, reason)) => {
                    assert_eq!(field, "file");
                    assert!(reason.contains("is a full path"), "{reason}");
                }
                other => panic!("expected invalid input for {full}, got {other:?}"),
            }
        }
        assert!(
            host.sketch_calls() == 0,
            "nothing is drawn when the input is wrong"
        );
    }

    #[test]
    fn preview_of_a_file_says_to_draw_instead_of_reading() {
        let mut host = FakeHost {
            file: Some(b"Test foil\n1 0\n0.5 0.06\n0 0\n0.5 -0.04\n1 0\n".to_vec()),
            preview: true,
            ..FakeHost::default()
        };
        let params = Params {
            source: Source::File,
            file: "test.dat".into(),
            ..Params::default()
        };
        match draw(&params, &mut host) {
            Err(ProfileError::Unsupported(reason)) => assert!(reason.contains("Draw Profile")),
            other => panic!("expected unsupported, got {other:?}"),
        }
        assert_eq!(host.sketch_calls(), 0);
        // A NACA airfoil needs no file, so its preview draws as usual.
        draw(&Params::default(), &mut host).unwrap();
        assert!(host.sketch_calls() > 0);
    }

    #[test]
    fn empty_params_use_the_defaults() {
        let params: Params = serde_json::from_str("{}").unwrap();
        assert_eq!(params.naca, "2412");
        assert_eq!(params.plane, Plane::XZ);
    }
}
