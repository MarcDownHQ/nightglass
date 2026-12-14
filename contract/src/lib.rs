//! The Nightglass plugin contract, `wit/provider.wit`, as Rust bindings for a plugin built for `wasm32-wasip2`.
//!
//! Implement [`Guest`] for your plugin type, and [`filter::Guest`], [`license::Guest`], [`sharing::Guest`] or [`progressive::Guest`] for the optional interfaces it
//! exports (each behind its Cargo feature), then call [`export!`] once with that type and those interfaces. A feature
//! only brings the bindings: a plugin exports what its `export!` names, whatever other crates in the build turn on.
//!
//! The generated code refers to this crate as `nightglass_plugin`: depend on it under that name, not a renamed one.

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
        inline: "package nightglass:plugin-filter; world filter { export nightglass:provider/filter@0.6.2; }",
        world: "nightglass:plugin-filter/filter",
        with: { "nightglass:provider/types@0.6.2": crate::types },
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
        inline: "package nightglass:plugin-license; world license { export nightglass:provider/license@0.6.2; }",
        world: "nightglass:plugin-license/license",
        with: { "nightglass:provider/types@0.6.2": crate::types },
        pub_export_macro: true,
        export_macro_name: "__export_license",
        default_bindings_module: "nightglass_plugin::license",
        runtime_path: "nightglass_plugin::wit_bindgen::rt",
    });

    pub use exports::nightglass::provider::license::Guest;
}

/// For a plugin some of whose channels must not be passed on to other viewers.
#[cfg(feature = "sharing")]
pub mod sharing {
    wit_bindgen::generate!({
        path: "wit",
        inline: "package nightglass:plugin-sharing; world sharing { export nightglass:provider/sharing@0.6.2; }",
        world: "nightglass:plugin-sharing/sharing",
        with: { "nightglass:provider/types@0.6.2": crate::types },
        pub_export_macro: true,
        export_macro_name: "__export_sharing",
        default_bindings_module: "nightglass_plugin::sharing",
        runtime_path: "nightglass_plugin::wit_bindgen::rt",
    });

    pub use exports::nightglass::provider::sharing::Guest;
}

/// For a plugin that returns live channels before its on-demand listings.
#[cfg(feature = "progressive")]
pub mod progressive {
    wit_bindgen::generate!({
        path: "wit",
        inline: "package nightglass:plugin-progressive; world progressive { export nightglass:provider/progressive@0.6.2; }",
        world: "nightglass:plugin-progressive/progressive",
        with: { "nightglass:provider/types@0.6.2": crate::types },
        pub_export_macro: true,
        export_macro_name: "__export_progressive",
        default_bindings_module: "nightglass_plugin::progressive",
        runtime_path: "nightglass_plugin::wit_bindgen::rt",
    });

    pub use exports::nightglass::provider::progressive::Guest;
}

/// Exports `$plugin` as the component's provider, with the optional interfaces named after it: `export!(MyPlugin)`,
/// `export!(MyPlugin, license)`, `export!(MyPlugin, filter, license, sharing)`. Each one named needs its Cargo feature, and the
/// plugin type must be a name in scope.
#[macro_export]
macro_rules! export {
    ($plugin:ident $(, $interface:ident)* $(,)?) => {
        $crate::bindings::__export_provider!($plugin);
        $($crate::__export_optional!($interface, $plugin);)*
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __export_optional {
    (filter, $plugin:ident) => {
        $crate::filter::__export_filter!($plugin);
    };
    (license, $plugin:ident) => {
        $crate::license::__export_license!($plugin);
    };
    (progressive, $plugin:ident) => {
        $crate::progressive::__export_progressive!($plugin);
    };
    (sharing, $plugin:ident) => {
        $crate::sharing::__export_sharing!($plugin);
    };
}
