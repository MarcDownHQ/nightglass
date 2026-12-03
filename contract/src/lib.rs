//! The Nightglass plugin contract, `wit/provider.wit`, as Rust bindings for a plugin built for `wasm32-wasip2`.
//!
//! Implement [`Guest`] for your plugin type, and [`filter::Guest`] or [`license::Guest`] when the `filter` or `license`
//! feature is on, then call [`export!`] once with that type.

#![no_std]

extern crate alloc;

extern crate self as nightglass_plugin;

pub use wit_bindgen;

#[doc(hidden)]
pub mod bindings {
    wit_bindgen::generate!({
        path: "wit",
        world: "provider",
        generate_unused_types: true,
        pub_export_macro: true,
        export_macro_name: "__export_provider",
        default_bindings_module: "nightglass_plugin::bindings",
        runtime_path: "nightglass_plugin::wit_bindgen::rt",
    });
}

pub use bindings::Guest;
pub use bindings::nightglass::provider::{http, log, storage, types};

/// For a plugin whose playbacks set `relay.filter`.
#[cfg(feature = "filter")]
pub mod filter {
    wit_bindgen::generate!({
        path: "wit",
        inline: "package nightglass:plugin-filter; world filter { export nightglass:provider/filter@0.6.0; }",
        world: "nightglass:plugin-filter/filter",
        with: { "nightglass:provider/types@0.6.0": crate::types },
        pub_export_macro: true,
        export_macro_name: "__export_filter",
        default_bindings_module: "nightglass_plugin::filter",
        runtime_path: "nightglass_plugin::wit_bindgen::rt",
    });

    pub use exports::nightglass::provider::filter::Guest;
}

/// For a plugin whose playbacks carry a `drm`.
#[cfg(feature = "license")]
pub mod license {
    wit_bindgen::generate!({
        path: "wit",
        inline: "package nightglass:plugin-license; world license { export nightglass:provider/license@0.6.0; }",
        world: "nightglass:plugin-license/license",
        with: { "nightglass:provider/types@0.6.0": crate::types },
        pub_export_macro: true,
        export_macro_name: "__export_license",
        default_bindings_module: "nightglass_plugin::license",
        runtime_path: "nightglass_plugin::wit_bindgen::rt",
    });

    pub use exports::nightglass::provider::license::Guest;
}

/// Exports `$plugin` as the component's provider, with the optional interfaces whose feature is on.
#[macro_export]
macro_rules! export {
    ($plugin:ident) => {
        $crate::bindings::__export_provider!($plugin);
        $crate::__export_filter_if_on!($plugin);
        $crate::__export_license_if_on!($plugin);
    };
}

#[cfg(feature = "filter")]
#[doc(hidden)]
#[macro_export]
macro_rules! __export_filter_if_on {
    ($plugin:ident) => {
        $crate::filter::__export_filter!($plugin);
    };
}

#[cfg(not(feature = "filter"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __export_filter_if_on {
    ($plugin:ident) => {};
}

#[cfg(feature = "license")]
#[doc(hidden)]
#[macro_export]
macro_rules! __export_license_if_on {
    ($plugin:ident) => {
        $crate::license::__export_license!($plugin);
    };
}

#[cfg(not(feature = "license"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __export_license_if_on {
    ($plugin:ident) => {};
}
