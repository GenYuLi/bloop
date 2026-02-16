use std::collections::HashMap;
use crate::synth::instrument::ParamDescriptor;

/// Convert instrument params to a TOML-compatible map string.
pub fn params_to_toml_map(params: &HashMap<String, f32>) -> String {
    let mut lines = Vec::new();
    let mut keys: Vec<&String> = params.keys().collect();
    keys.sort();
    for key in keys {
        lines.push(format!("{} = {}", key, params[key]));
    }
    lines.join("\n")
}

/// Convert instrument params to .bloop @param format lines.
pub fn params_to_bloop_directives(params: &HashMap<String, f32>) -> String {
    let mut lines = Vec::new();
    let mut keys: Vec<&String> = params.keys().collect();
    keys.sort();
    for key in keys {
        lines.push(format!("    @param {} {}", key, params[key]));
    }
    lines.join("\n")
}

/// Build a HashMap from ParamDescriptors (using non-default values only).
pub fn descriptors_to_map(descriptors: &[ParamDescriptor]) -> HashMap<String, f32> {
    let mut map = HashMap::new();
    for p in descriptors {
        if (p.value - p.default).abs() > f32::EPSILON {
            map.insert(p.id.to_string(), p.value);
        }
    }
    map
}

/// Generate a full TOML preset file content.
pub fn generate_preset_toml(
    name: &str,
    instrument: &str,
    params: &HashMap<String, f32>,
) -> String {
    let mut out = format!("# Bloop preset: {} ({})\n\n", name, instrument);
    out.push_str(&format!("name = \"{}\"\n", name));
    out.push_str(&format!("instrument = \"{}\"\n\n", instrument));
    out.push_str("[params]\n");
    out.push_str(&params_to_toml_map(params));
    out.push('\n');
    out
}
