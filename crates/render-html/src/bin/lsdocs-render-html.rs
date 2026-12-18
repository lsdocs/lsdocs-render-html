//! `lsdocs-render-html`: the plugin as an executable. `run-plugin` serves
//! it.

use std::process::ExitCode;

fn main() -> ExitCode {
    lsdocs_plugin_sdk::main(lsdocs_render_html::plugin())
}
